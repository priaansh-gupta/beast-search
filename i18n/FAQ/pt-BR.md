# Perguntas Frequentes do Beast Search (`bs`)

Referência direta e verificada (**`500` perguntas e respostas**) para desenvolvedores, equipes e agentes de IA que utilizam o Beast Search (`bs`) **`v0.5.0`** (MSRV `1.101`, `14` crates pure safe-Rust, servidor MCP de 1 ferramenta `bs_run` com `53` ações canônicas).

> **Nota de localização:** Títulos das seções, navegação e introdução estão em português brasileiro; flags de CLI, nomes de ação, códigos de erro, URLs, blocos de código e detalhes técnicos canônicos são mantidos idênticos ao [`FAQ.md`](../../FAQ.md) `v0.5.0` para precisão máxima.

Voltar para [README.md](../README/pt-BR.md) · [Índice de Documentação](../../docs/README.md) · [Recursos](../../FEATURES.md) · [Benchmarks](../../BENCHMARKS.md) · [Instalação](../../INSTALLATION.md)

---

## 1. Núcleo e Zero-Key

### What is Beast Search (`bs`) in one paragraph?

Beast Search (`bs`) is a pure safe-Rust command-line tool, 1-tool MCP server (`bs_run`), and 4-language SDK for web search, stealth fetching, structured extraction, research, markets, security checks, and local file intelligence. Version `0.5.0` compiles to a single standalone binary built on MSRV `1.101` (`AGPL-3.0-only`) with zero mandatory API keys, zero Node.js/Python/Docker runtime dependencies, and zero headless browser requirements.

### Why does Beast Search enforce zero mandatory API keys?

Mandatory API keys create sign-up friction, per-credit billing anxiety, and secret-management risk inside AI coding agents. By relying on direct public endpoints, curated open data packs, pure-Rust parsers, and multi-engine search fallbacks, `bs` works out of the box immediately after install. Only optional social reads against gated platforms benefit from a manual burner-account session via `bs auth`.

### Does Beast Search require Python, Node.js, Deno, Docker, or Chromium?

No. The `bs` binary runs natively on Windows, macOS, and Linux with zero external scripting runtimes, container engines, or browser installations. Language launchers such as `npx @priaansh-gupta/beast-search` or `uvx --from beast-search-cli bs` simply download and SHA-256-verify the prebuilt Rust binary before executing it.

### How many crates make up the Beast Search `v0.5.0` workspace?

The workspace consists of **14** pure safe-Rust library and binary crates (`bs-core`, `bs-extract`, `bs-challenge`, `bs-search`, `bs-crawl`, `bs-mcp`, `bs-cli`, `bs-social`, `bs-dev`, `bs-local`, `bs-jobs`, `bs-research`, `bs-osint`, and `bs-sdk`). The legacy orphan `bs-news` crate was merged into `bs-social::news` so news feeds, RSS/Atom parsing, and social signals share one coherent networking and safety layer.

### What does `#![forbid(unsafe_code)]` mean across the workspace?

Every library crate root and `bs-cli/src/main.rs` enforces `#![forbid(unsafe_code)]` alongside the workspace lint `unsafe_code = "forbid"` in `Cargo.toml`. That compiler-enforced guarantee prevents raw pointer dereferences, manual memory aliasing bugs, and ad-hoc FFI blocks anywhere inside Beast Search's own source code.

### What Rust version and edition does `bs` `v0.5.0` require?

Beast Search `v0.5.0` uses Rust Edition `2024` and sets `rust-version = "1.101"` (verified on `rustc 1.101.0`). It takes advantage of modern Rust `1.101` features such as `trim-paths = "object"` in release builds, `#[optimize(size)]` and `#[optimize(speed)]` hints, redacted `Debug` formatting via `field_with`, `String::into_chars`, and `Vec::try_remove`.

### What is `trim-paths = "object"` in the release profile?

Setting `trim-paths = "object"` in `[profile.release]` instructs Cargo and `rustc` to strip local absolute filesystem paths from compiled release objects and panic messages. That improves build reproducibility and avoids leaking developer usernames or workspace directories inside distributed `bs` binaries.

### Does Beast Search ship any new mandatory C FFI dependencies?

No. Pure-Rust crates handle the major `v0.5.0` subsystems: `ruzstd` for pack decompression, `chacha20poly1305` and `getrandom` for AEAD auth storage, `ed25519-dalek` for manifest signature verification, `hmac` and `sha2` for hashing, `quick-xml` for streaming XML/OPML, `feed-rs` for feeds, `grep-searcher`/`grep-regex` for local search, `jaq-core` for JSON slicing, `dom_smoothie` for readability pruning, and `serde-sarif` for SARIF reports. Only the three pre-existing transitive `zstd-sys` chains documented in `deny.toml` remain in the dependency graph.

### How does `static-embed` work without cloud API calls?

When installed, `bs` supports a custom-packed local semantic indexing asset (`static-embed`, roughly `29 MiB` cached on disk and `~3.7 MiB` packed, integrity-verified via SHA-256). It runs entirely on your local CPU with zero outbound embedding requests and falls back gracefully to deterministic scoring when running offline or without cached assets.

### How does `compact-extract` handle structured extraction?

`compact-extract` runs fast, pure-Rust deterministic parsers, including `JSON-LD`, hydration blobs, HTML tables, DOM text density, and PDF/markup extractors, with zero neural extraction download. You get predictable latency, reproducible output, and clean offline execution without hauling multi-hundred-megabyte model weights onto disk.

### What are the 10 Tier-A `ruzstd` data packs?

Tier-A packs are permissively licensed reference datasets (`CC0-1.0`, `Unlicense`, or `US-Gov-PD`) compressed with pure-Rust `ruzstd` and verified against SHA-256 pins in `sources/pack_manifest.toml`. Together they total `636,640` bytes compressed, well under the strict `15 MiB` (`15,728,640` bytes) aggregate cap, and they load safely offline with decompression bomb limits.

### How are Tier-B runtime data packs different from Tier-A packs?

Tier-B packs hold larger or differently licensed community catalogs (such as runtime URL-cleaning rules, extended ATS slugs, or OSINT username rule lists) that must not be bundled inside the core binary. Instead, `bs sources sync` downloads them on demand over HTTPS with `PinnedResolver` SSRF protection, SHA-256 verification, and clean `--offline` fallback when unavailable.

### What are overlays and BYO custom sources in Beast Search?

Overlays are declarative TOML configuration files under `sources/` (for example `finance.toml`, `legal.toml`, `safety.toml`, `leads.toml`, `markets.toml`, `trade.toml`, `ats.toml`, `feeds.toml`, `threat_feeds.toml`, `privacy_grades.toml`, and `startup-directories.toml`) that describe curated public endpoints and parsing hints. You can also bring your own (BYO) custom sources with optional scoped credentials stored via `bs auth` under `source:<id>`, expanding domain commands without hardcoding URL lists or leaking secrets.

### Why is `AGENTS.md` used instead of host-specific instruction files?

Beast Search stays tool-agnostic so it works identically across all 12 supported MCP hosts (`antigravity`, `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed`, and `opencode`). Placing canonical agent guidance in `AGENTS.md` and `rules/beast-search.md` avoids maintaining diverging rule files per vendor IDE.

### How many workflow recipes come bundled in `recipes/`?

Ten ready-to-run JSON workflow presets ship in `recipes/`: `consumer-vet-company.json`, `event-planner.json`, `expat-city-brief.json`, `founder-launch-scan.json`, `last30days-pulse.json`, `paper-code-audit.json`, `parent-recall-check.json`, `security-advisory-brief.json`, `storm-brief.json`, and `travel-brief.json`. Each preset chains real `bs` steps into a repeatable multi-step briefing you can customize or inspect.

### How many guides are inside `docs/`?

The repository ships **68** Markdown guides indexed from [docs/README.md](../../docs/README.md). They cover core web search and fetching, developer/security/design tools, data/markets/commerce/discovery workflows, local file search, 1-tool `bs_run` MCP usage, `auth`, `analytics`, `hooks`, `runtime`, `monitoring`, and all 4 SDKs.

### How many automated tests verify `v0.5.0`?

Beast Search `v0.5.0` is verified by **5,099** Rust tests (plus **53** doc tests) and **71** Go/Python/TypeScript SDK tests, totaling **5,170** automated tests with `0` failures and `0` ignored tests. Coverage includes unit tests, the 53-action `bs_run` contract matrix, `assert_cmd` CLI checks, `wiremock` HTTP fault injection, `proptest` property tests, and `insta` golden snapshots.

### What is the fastest way to verify my `bs` installation works offline?

Run `bs --version` followed by `bs status --json`. Both commands operate strictly offline with zero network calls, returning the compiled binary version, canonical data/cache paths, active runtime asset status, pack health, and `redb` store status in clean JSON.

### How does `bs` behave when `BS_OFFLINE=1` is set?

Setting `BS_OFFLINE=1` tells Beast Search and its runtime fetcher to skip outbound downloads and remote update checks. Offline-capable actions, such as `status`, `help`, `local`, `git`, `fonts`, `colors`, `apis`, `free`, `design` linting, and cached `PageCache` reads, continue functioning while network-dependent commands return clean, explicit offline error envelopes instead of hanging.

### What does `bs config` control?

`bs config` manages persistent local preferences such as onboarding dismissal (`first_run_seen`), session reminder thresholds (`remind_after_sessions`), and policy defaults. It stores settings under the single canonical OS configuration directory resolved by `bs-core::paths` so CLI, MCP, and installer agree on where state lives.

### Is Beast Search a replacement for a full headless browser?

No. `bs` excels at fast HTTP/TLS-impersonated fetching, structured extraction, multi-engine search, and curated API lookups at a fraction of Chromium's memory footprint. For heavily interactive SPAs requiring real DOM clicks, multi-step visual login flows, or screenshot pixel rendering, pair `bs` with a dedicated browser automation tool.

### How does Beast Search format structured output for scripts and agents?

Pass `--json` (or `--json=true`) to emit machine-readable JSON on `stdout`, while warnings and diagnostics stay on `stderr`. Option pre-parsing stops at `--`, ensuring literal queries starting with hyphens are treated as user input rather than CLI flags.

### What happens when a user passes an unknown subcommand or typo?

Beast Search intercepts Clap and runtime argument failures and emits a structured `ErrorEnvelope` containing `code`, `message`, `retryable`, `did_you_mean`, `retry_example`, and `hint`. Both humans and AI agents can immediately self-correct without guessing flag syntax from raw tracebacks.

### Does `bs` send any telemetry back to the maintainer?

No. Beast Search has zero phone-home telemetry, zero crash-reporting beacons, and zero background analytics uploads. Optional usage metrics requested via `bs analytics` are stored strictly locally in `redb` with CSPRNG-rotated daily salts and a 90-day retention TTL.

### Why are `FEATURES.md`, `BENCHMARKS.md`, and `llms-full.txt` maintained alongside `README.md`?

Different readers need different entry points: [README.md](../../README.md) gives a concise overview and install commands, [FEATURES.md](../../FEATURES.md) summarizes all workflows in crisp single-line rows, [BENCHMARKS.md](../../BENCHMARKS.md) documents reproducible measurements from `benchmarks/v0.5.0.json`, and [llms-full.txt](../../llms-full.txt) packages clean context for LLM indexing and documentation search.

### Are there any deprecated legacy on-device AI commands or wrappers left in `v0.5.0`?

The legacy orphan on-device helper module and old deprecated SDK wrappers from earlier releases have been removed in `v0.5.0`. If an older configuration or script still references those removed settings, `bs` emits a clear deprecation warning and ignores them instead of failing startup.

### Does Beast Search perform scanned-image text recognition or multimodal image inference?

No. Beast Search does not bundle optical character-recognition engines or multimodal image-understanding models. For PDFs, `bs extract` uses pure-Rust text and layout extraction (handling `ToUnicode`/CMap text layers cleanly) and reports when a PDF appears to be scanned so you can route it to a specialized tool.

### How does Beast Search keep binary size reasonable while supporting 40+ workflows?

The release profile enables `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, and `trim-paths = "object"`. Cold CLI help, static catalog builders, and schema formatters also carry `#[optimize(size)]` hints so rarely executed text doesn't bloat hot instruction caches.

### What is the difference between `bs` CLI commands and `bs_run` MCP actions?

Both expose the same underlying safe-Rust domain crates (`bs-search`, `bs-extract`, `bs-dev`, `bs-jobs`, `bs-osint`, `bs-social`, `bs-local`, `bs-research`, `bs-crawl`). The CLI provides ergonomic subcommands, flags, and terminal formatting for humans and shell scripts, while `bs mcp` exposes a single `bs_run` tool with **53** canonical read-only actions optimized for LLM tool-calling token budgets.

### Can Beast Search run completely inside a read-only filesystem?

Yes. The official Docker invocation runs with `--read-only --cap-drop ALL --memory 64m` for stdio MCP sessions. Read-only actions and `bs status --json` never attempt to create SQLite/`redb` files when the database path is absent on disk.

### How does `bs` protect against prompt injection from fetched web pages?

When `wrap_untrusted` is enabled (the default recommendation for agents), fetched and searched external text is delimited inside explicit untrusted-content boundary markers via `delimit_untrusted`. That helps downstream AI agents distinguish passive retrieved data from trusted system or user instructions.

### What is the significance of `bs markets` (`#53`) in `v0.5.0`?

`markets` is the 53rd canonical action added in `v0.5.0`, providing read-only global macro, central-bank, trade, SEC filing, crypto/DeFi, and sanctions-list lookups across dozens of countries. It returns structured public data alongside a mandatory informational disclaimer reminding callers that outputs are not financial advice.

### Can I embed Beast Search crates directly inside my own Rust application?

Yes. The workspace exposes clean library crates and the typed `bs-sdk` crate (`0.5.0`) with builders, hooks, and SSRF-safe webhook helpers. Because the workspace license is `AGPL-3.0-only`, verify your downstream distribution obligations before shipping derivative binaries or hosted network services.

### How do I check whether a feature is safe to use in an automated CI pipeline?

Look for offline/read-only flags (`--offline`, `--json`, `--quiet`, `--no-color`) and check `bs status --json` first. All CLI commands return deterministic exit codes matching the JSON `exit_code` field, and `bs audit --format sarif` emits standard SARIF JSON suitable for CI security dashboards.

### Where can I find translations of the README, docs, and FAQ?

Beast Search maintains synchronized documentation across **19** languages inside `i18n/` (`ar`, `bn`, `de`, `es`, `fr`, `hi`, `id`, `it`, `ja`, `ko`, `pl`, `pt-BR`, `ru`, `sw`, `ta`, `tr`, `ur`, `vi`, and `zh-CN`). Each language directory mirrors the core docs, `README.md`, and the 500-question `FAQ.md` structure.

## 2. Instalação, TUI, 12 Hosts e Hooks

### What is the fastest way to install Beast Search on a machine with Node.js?

Run `npx @priaansh-gupta/beast-search` (or `npm install -g @priaansh-gupta/beast-search && bs install`) on Node.js 18 or newer. The npm launcher downloads the matching platform release archive, checks its SHA-256 checksum, and launches the interactive `bs install` setup without needing Rust installed.

### How do I install Beast Search with Homebrew on macOS or Linux?

Run `brew install priaansh-gupta/search/beast-search`. Homebrew places `bs` directly on your `PATH` and tracks the release archive checksum declared in the formula so upgrades stay repeatable with `brew upgrade beast-search`.

### How do I install Beast Search on Windows with Scoop?

Run `scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search`. Scoop manages the single `bs.exe` executable cleanly inside your user profile without requiring Administrator privileges or modifying system directories.

### How do I install Beast Search using Cargo Binstall?

If you already use Rust tooling, run `cargo binstall bs-cli` to fetch the prebuilt release binary for your target triple. That avoids compiling the entire 14-crate workspace and BoringSSL/TLS dependencies from scratch.

### How do I install Beast Search with Python (`uvx` or `pip`)?

Run `uvx --from beast-search-cli bs --version` to invoke the verified binary launcher without installing Node.js or Rust. You can also install the separate typed Python SDK (`pip install beast-search`) when you want programmatic Python wrappers around the local `bs` CLI.

### How do I run Beast Search via Docker?

Execute `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` for a hardened stdio MCP server. The container drops all Linux capabilities, enforces a read-only root filesystem, and runs comfortably inside a 64 MiB memory limit.

### How do I build Beast Search from source?

Install Rust `1.101.0` or newer (with CMake, NASM, and your platform C toolchain for the pre-existing transitive TLS dependency), then run `cargo build --release -p bs-cli --locked`. The compiled binary lands at `target/release/bs` (or `target\release\bs.exe` on Windows) with fat LTO and `trim-paths = "object"` enabled.

### Are prebuilt release binaries SHA-256 verified during install?

Yes. The npm launcher (`@priaansh-gupta/beast-search`), Python CLI launcher (`beast-search-cli`), Homebrew formula, Scoop manifest, Winget manifest, and AUR `PKGBUILD` all pin SHA-256 digests against the official release artifacts. Runtime downloads inside `bs update` and `bs sources sync` also enforce strict SHA-256 checks before swapping files into place.

### Which 12 AI coding hosts and IDEs does `bs install` support?

`bs install` detects and configures **12** hosts: `antigravity`, `claude`, `claude-code`, `claude-desktop`, `cursor`, `codex`, `gemini`, `vscode`, `windsurf`, `cline`, `zed`, and `opencode`. Each host receives only the configuration format it expects without altering or deleting your sibling MCP servers.

### How do I preview what `bs install` will modify before writing any files?

Run `bs install --dry-run` (optionally combined with `--client <host>`). Dry-run mode prints every target config path and proposed change without touching your filesystem so you can audit edits before confirming.

### How do I install Beast Search into Google Antigravity?

Run `bs install --client antigravity`. The installer registers the `bs_run` MCP server configuration and copies the unified skill and rule assets into the expected Antigravity plugin layout so `bs` is immediately available across sessions.

### How do I install Beast Search into the `claude-code` CLI host?

Use the marketplace commands `/plugin marketplace add priaansh-gupta/beast-search` followed by `/plugin install beast-search@beast-search`, or run `bs install --client claude-code`. The `.claude-plugin/plugin.json` manifest wires the `bs_run` MCP server, unified skill, rules, and fail-open hooks cleanly.

### How do I configure Beast Search for the `claude-desktop` host?

Run `bs install --client claude-desktop`. It updates the `claude-desktop` JSON MCP server configuration safely with atomic writes and leaves any existing servers intact.

### How do I connect Beast Search to Cursor?

Run `bs install --client cursor`. That installs the MCP server entry along with `.cursor-plugin/plugin.json` and `.cursor/rules/beast-search.mdc` so Cursor agents discover `bs_run` and follow its token-budget defaults automatically.

### How do I connect Beast Search to the `codex` CLI host?

Run `bs install --client codex`. It registers the `.codex-plugin/plugin.json` manifest and `bs_run` MCP command using Codex CLI's expected configuration format.

### How do I connect Beast Search to the `gemini` CLI host?

Run `bs install --client gemini`. It configures `gemini-extension.json` and wires the `bs_run` stdio server so the `gemini` CLI host can invoke all 53 canonical read-only actions.

### How do I connect Beast Search to VS Code, OpenCode, Windsurf, Cline, or Zed?

Run `bs install --client vscode` (or `opencode`, `windsurf`, `cline`, or `zed`), or launch `bs install` with no flags to pick multiple hosts interactively in the TUI. Each client adapter writes the exact schema that editor expects for stdio MCP servers.

### How does the Clack-style interactive TUI behave when colors are disabled?

When `NO_COLOR` is set or `TERM=dumb`, the Rusty TUI automatically switches to clean plain ASCII prompts without ANSI escape codes. It also refuses to widen `allow_local_roots` implicitly, local filesystem access stays fail-closed unless you opt in explicitly.

### Does `bs install` ever overwrite my existing MCP servers?

No. The installer parses each client's existing configuration, merges only the `beast-search` entry, and preserves sibling MCP server definitions, comments where supported, and unrelated environment variables.

### How do I cleanly remove Beast Search from all configured IDEs?

Run `bs uninstall`. It reverses only the entries created by `bs install`, leaving sibling MCP servers and unrelated IDE settings untouched.

### Can `bs install` be run non-interactively in CI or dotfile scripts?

Yes. Passing `--client <name>` (or explicit flags like `--dry-run`) avoids blocking on interactive terminal prompts so you can automate provisioning across fresh developer laptops or devcontainers.

### What is the unified skill layout under `skills/beast-search/`?

Instead of scattering 31 separate skill folders into agent context windows, `v0.5.0` ships **1** unified skill (`skills/beast-search/SKILL.md`) paired with **7** lazy-loaded reference guides under `skills/beast-search/references/`: `academia-security.md`, `auth-safety.md`, `business-life.md`, `dev-design-audit.md`, `local-analytics.md`, `research-web.md`, and `social-media-news.md`. That keeps idle token overhead minimal while preserving deep per-domain guidance when needed.

### Why are there 7 lazy reference files instead of one huge `SKILL.md`?

Loading every domain flag and example at session startup wastes thousands of context tokens on every turn. Splitting deep guidance into 7 focused files lets an agent read only the reference file relevant to the user's current request (such as `research-web.md` or `dev-design-audit.md`).

### What is the purpose of `hooks/hooks.json` and `bs hook`?

`hooks/hooks.json` declares lightweight lifecycle hooks that invoke `bs hook` instead of fragile inline `node -e` scripts. It reads JSON on `stdin` and writes JSON on `stdout` so editors receive consistent, zero-Node session startup hints without slowing down IDE launches.

### What happens if `bs hook` fails, times out, or cannot find the binary?

`bs hook` is designed to fail open: it exits `0` and outputs `{}` so a missing binary, restricted environment, or unexpected payload never blocks or breaks your coding session. It also detects `CI=1` and stays quiet in automated pipelines.

### How fast is `bs hook` on Linux, macOS, and Windows?

`bs hook` is engineered to stay well under `50 ms` on Linux/macOS and under `200 ms` on Windows. Because it runs directly as a tiny Rust invocation with zero Node.js VM startup, it adds negligible latency to IDE hooks.

### Does `bs hook` work when the binary path contains spaces on Windows?

Yes. Windows hook handling quotes paths properly and uses Rust `1.101` `CommandExt::inherit_handles` and `ExitCodeExt` improvements so paths under `C:\Program Files\` or user folders with spaces execute reliably without shell-splitting errors.

### Why was the legacy root `hooks.json` removed in `v0.5.0`?

Earlier releases maintained two conflicting hook files with different JSON schemas. Consolidating onto `hooks/hooks.json` backed by `bs hook` eliminates schema drift across plugins and removes the need for inline JavaScript one-liners.

### What is `server.json` in the repository root?

`server.json` is the MCP Registry metadata manifest describing Beast Search's `bs_run` server, version (`0.5.0`), repository URL, and concise description (`<= 100` characters). Automated checks verify that its version stays synchronized with `Cargo.toml` and plugin manifests.

### What is `mcpb/manifest.json`?

`mcpb/manifest.json` packages Beast Search as an MCP Bundle (`.mcpb`) exposing the single `bs_run` tool. It allows MCP-bundle-aware desktop clients to inspect metadata, version compatibility, and launch arguments without manual JSON editing.

### Does `bs install` enable the `local` filesystem action automatically?

No. By default, `allow_local_roots` is written as an empty array (`[]`), keeping every local-path MCP action fail-closed until you explicitly configure allowed directories. That prevents a newly connected AI agent from reading arbitrary files on disk unexpectedly.

### How do I pass explicit allowed directories for `bs` local-path MCP actions?

Configure `allow_local_roots` explicitly in your MCP server arguments or host config with the exact absolute directories you want the agent to inspect (for example your active project workspace). Sensitive system paths and credential files remain blocked even inside allowed roots.

### How does `bs update` upgrade the binary safely?

`bs update` checks for the latest release manifest, verifies the downloaded archive's SHA-256 digest (and detached signature where applicable), and performs an atomic replacement of the executable. If `BS_OFFLINE=1` or `--quiet` is active, it suppresses interactive chatter or skips network checks cleanly.

### How do I verify and sync Tier-A/Tier-B data packs after installing?

Run `bs sources verify` to check local pack integrity, SHA-256 hashes, and license metadata offline, or `bs sources sync` to fetch updated Tier-B runtime packs over HTTPS. If you are offline, `bs sources sync --offline` keeps existing verified caches without throwing fatal errors.

### Where does Beast Search store its data, cache, and configuration files?

`bs-core::paths` resolves one canonical OS-appropriate base directory across CLI, MCP, and installer, using `%LOCALAPPDATA%`/`%APPDATA%` conventions on Windows, `~/Library/Application Support` and `~/Library/Caches` on macOS, and `$XDG_DATA_HOME`/`$XDG_CACHE_HOME`/`$XDG_CONFIG_HOME` on Linux. Consolidating all four legacy directory lookups prevents split caches and mismatched `status --json` output.

### Can I override where Beast Search stores its cache or data on disk?

Yes, standard XDG/OS environment variables respected by `bs-core::paths` let you relocate caches or isolate temporary CI test runs without polluting your main user profile.

### How do I confirm the installed `bs` version matches the MCP server my IDE launches?

Run `bs --version` in your terminal and compare it against the `version` reported inside `bs status --json` or your IDE's MCP inspector. If you have multiple copies on `PATH` (for example both Scoop and Cargo), `which bs` (Linux/macOS) or `Get-Command bs` (PowerShell) shows which binary takes precedence.

### What should I do if my antivirus flags a freshly compiled Rust binary on Windows?

Windows Defender occasionally performs heuristic scans on newly generated unsigned binaries inside `target/` or `.tmp/`. Adding a local exclusion for your development `target/` directory avoids repeated I/O stalls during builds; official release binaries always ship with reproducible SHA-256 checksums for verification.

### Does `bs install` support updating an already-installed host configuration?

Yes. Re-running `bs install --client <host>` updates the existing `beast-search` block idempotently with the current binary path and `v0.5.0` defaults without duplicating entries.

### Does `bs` install shell completions?

Yes, the CLI provides standard completion generation options so Bash, Zsh, Fish, and PowerShell users can tab-complete subcommands and flags directly in their terminal.

### Why does `bs install` no longer accept MCP `--mode` or `--tools` flags?

In `v0.5.0`, the MCP server always exposes the single unified `bs_run` tool rather than asking users to choose between multiple confusing tool-exposure modes. To restrict which actions an agent may call, set `BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`, or `BS_DENY_ACTIONS` in the server environment.

### Are domain-level `--mode` flags like `extract --mode structured` still supported?

Yes. Only the obsolete MCP server-exposure `--mode` flag was removed. Domain-specific flags such as `bs extract --mode structured` or `bs prospects --mode ...` remain active and unchanged.

### How do I run `bs mcp` in Streamable HTTP mode instead of stdio?

Launch `bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"`. Binding to loopback (`127.0.0.1`) with an explicit bearer token prevents exposing your local search server unauthenticated on a LAN interface.

### Can multiple IDE windows connect to `bs mcp` over stdio at the same time?

Yes. Each IDE window typically spawns its own lightweight `bs mcp` stdio process (`~11–12 MiB` RSS idle). The `redb` store and spooling layer handle concurrent cross-process access safely without corrupting analytics or cache state.

### What happens if `bs` is installed via `npm` on a platform without a prebuilt binary?

The npm launcher detects unsupported OS/architecture triples cleanly, prints an informative error pointing to `cargo install` or building from source with Rust `1.101+`, and exits non-zero rather than silently installing a broken stub.

### Does Beast Search require administrator or `sudo` privileges to install?

No. npm global user prefixes, Homebrew (Apple Silicon), Scoop, `cargo binstall`, `uvx`, and `bs install` all operate inside user-writable directories.

### How do I inspect the exact JSON manifest that `claude-code` or `cursor` reads?

Inspect `.claude-plugin/plugin.json`, `.cursor-plugin/plugin.json`, `.codex-plugin/plugin.json`, `gemini-extension.json`, or `plugin.json` directly in the repository root. All manifests are version-locked to `0.5.0` by `the manifest sync check`.

### Why does `bs install` check `bs status --json` or version compatibility after setup?

Confirming the binary executes cleanly immediately after install catches missing `PATH` entries, permission issues, or mismatched executable paths before you switch back into your editor.

### Can I keep Beast Search's `bs_run` installed in one IDE while uninstalling it from another?

Yes. Use `bs uninstall --client <host>` to remove only that specific client's registration without touching other IDEs configured on the same machine.

### Does the TUI support selecting multiple hosts at once?

Yes. Running `bs install` interactively opens a multi-select Clack-style checklist showing detected hosts on your machine so you can toggle several editors in one pass.

### How do I upgrade from a `v0.4.x` install to `v0.5.0`?

Update the binary via your package manager or `bs update`, then re-run `bs install` to migrate away from the old multi-tool MCP config and legacy `node -e` hooks to the unified `bs_run` server and `bs hook` binary. Check [UPGRADING.md](../../UPGRADING.md) for the full list of removed legacy flags.

### What happens to old `hooks.json` entries after upgrading?

Re-running `bs install` replaces stale hook registrations with the new `hooks/hooks.json` definition pointing directly to `bs hook`. You no longer need Node.js installed just to run session-start hooks.

### Does `bs` support Linux `musl` static builds without `libdbus-1-dev`?

Yes. Keyring integration uses `keyring` v4 modular native backends without pulling `sync-secret-service` / `libdbus-1-dev` C dependencies on `x86_64-unknown-linux-musl`. If no OS keyring store is available at runtime, `bs auth` fails closed with `KEYRING_UNAVAILABLE`.

### How do I test that my `bs mcp` stdio server starts cleanly from PowerShell or Bash?

Send a JSON-RPC `initialize` request followed by `tools/list` over `stdin` to `bs mcp`, or run the quick Python smoke check in [docs/mcp.md](../../docs/mcp.md). You should see exactly one tool (`bs_run`) returned with `readOnlyHint: true` and `0` stderr errors.

### Are the Windows, macOS, and Linux binaries functionally identical?

Yes. All 14 crates compile across all three operating systems with identical `bs_run` schemas, 53 canonical actions, pack loaders, and JSON error envelopes. Minor differences are limited to OS-native keyring backends, canonical cache directories, and Windows-specific path/handle hygiene (`inherit_handles`, 8.3 denylist checks, and rename retry backoff).

## 3. MCP bs_run, batch e Orçamentos de Tokens

### What is the 1-tool `bs_run` MCP architecture?

Instead of registering dozens of separate MCP tool schemas into every LLM prompt, `bs mcp` exposes a single tool named `bs_run`. Callers pass `action` (one of **53** canonical actions) plus compact typed parameters or `params_json`, cutting idle tool-definition token overhead dramatically while preserving full capability across every domain crate.

### Why did Beast Search replace 48 separate MCP tools with `bs_run`?

Registering 48 verbose JSON schemas burns thousands of tokens on every turn even when an agent never calls most tools. A single `bs_run` definition stays compact in context, pairs with lazy `action: "help"` cards (`<350` tokens on demand), and eliminates tool-selection confusion across smaller or faster models.

### What MCP tool annotations does `bs_run` advertise?

`bs_run` advertises `readOnlyHint: true`, `destructiveHint: false`, and `idempotentHint: true`. All 53 actions enforce read-only execution semantics in MCP mode (for example `watch` and `analytics` only inspect state, and `skill_search` refuses unexpected disk writes unless explicitly allowed).

### Is the `bs_run` JSON schema compatible with `strict: true` function-calling validators?

Yes. Automated `jsonschema` validation verifies that the `bs_run` schema avoids `oneOf`, `anyOf`, and `maxItems` constructs rejected by strict structured-output validators. Every declared property follows predictable JSON Schema types so strict function-calling APIs accept it unmodified.

### Which MCP protocol versions does `bs mcp` advertise?

`bs mcp` defaults to `2025-11-25` during `initialize` and advertises both `2026-07-28` and `2025-11-25` via `server/discover`. Static discovery and tool-list responses include a cache TTL hint (`DEFAULT_CACHE_TTL_MS = 300_000`) to avoid redundant reloads.

### How does `action="help"` keep token usage low?

Calling `bs_run` with `action: "help"` (and an optional `topic` / action name) returns a concise card under `350` tokens describing the action's purpose, key flags, and a minimal example. Agents pay for detailed parameter docs only for the specific action they are about to run.

### What are `BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`, and `BS_DENY_ACTIONS`?

They are server-side startup environment variables that configure `ActionPolicy` for `bs_run`. Setting `BS_POLICY_PROFILE=read-only` excludes `watch`, `analytics`, and `local`; `BS_ALLOW_ACTIONS` takes a comma-separated allowlist; and `BS_DENY_ACTIONS` takes a comma-separated denylist.

### What is the precedence order among `ActionPolicy` environment variables?

Precedence is strictly `deny_actions` > `allow_actions` > `profile`. If an action appears in `BS_DENY_ACTIONS`, it is blocked even if it also appears in `BS_ALLOW_ACTIONS` or is permitted by `BS_POLICY_PROFILE`.

### What happened to `bs_config` in `v0.5.0`?

`bs_config` was removed from the MCP surface because exposing runtime policy mutation to an AI agent would undermine least-privilege boundaries. Policy filtering is now strictly host-controlled via startup environment variables (`BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`, `BS_DENY_ACTIONS`).

### What is `DEFAULT_MCP_MAX_CHARS` and why does it exist?

`DEFAULT_MCP_MAX_CHARS` is `120_000` characters. When callers omit explicit `max_chars` and `budget_tokens`, `bs mcp` applies this outbound ceiling so compaction and spill-to-disk engage cleanly before huge pages can overflow stdio JSON-RPC frame limits.

### How does `budget_tokens` work across `bs_run` actions?

Passing `budget_tokens` tells `bs` to compact, rank-pack, or truncate tool output to fit approximately within that token allowance. It applies consistently across search, fetch, extract, research, and batch workflows so agents never blow up their context window on a single noisy webpage.

### What is the difference between `max_chars` and `budget_tokens`?

`max_chars` sets an exact hard ceiling in characters, while `budget_tokens` targets an approximate LLM token count and pairs with smarter structural compaction (preserving headings, code fences, and trailing cursor metadata). Both respect UTF-8 character boundaries so output never splits a multi-byte character.

### What does `text_only: true` do?

Enabling `text_only: true` strips decorative markup, extraneous metadata boilerplate, and low-signal formatting from tool responses. It is the recommended default for research and lookup loops where an agent only needs clean readable facts.

### What does `wrap_untrusted: true` do?

When `wrap_untrusted: true` is active, external text returned from web searches, fetched pages, feeds, or local documents is wrapped in explicit boundary delimiters via `delimit_untrusted`. That gives LLM hosts a clear structural signal separating passive retrieved data from executable instructions.

### How does `PageCache` paginate large fetched documents?

`PageCache` slices oversized responses in UTF-8-safe character offsets (`PAGE_CHARACTERS = 40_000` per page) and returns a cursor so callers can fetch subsequent slices without re-requesting the remote server. Pagination preserves the trailing cursor footer outside truncation so agents never lose their place.

### Does `css_selector` still benefit from `PageCache`?

Yes. In `v0.5.0`, `tools_exec.rs` routes `css_selector` extractions through `PageCache` rather than bypassing the cache. That lets agents inspect multiple slices or selectors of the same fetched document rapidly with zero duplicate network traffic.

### What is `snapshot_hash` in `PageCache` responses?

`snapshot_hash` is a deterministic content hash attached to cached page snapshots. It helps agents verify whether two paginated reads came from the exact same captured document or whether an underlying page refreshed between calls.

### What does `SessionDedup` do during multi-turn search sessions?

`SessionDedup` tracks URLs already surfaced inside the current MCP session so repeated `search` or `search_batch` calls can filter duplicate URLs automatically. That saves context tokens and nudges exploration toward fresh corroborating sources.

### What is `coerce.rs` and how does it help smaller models?

`coerce.rs` normalizes minor argument quirks, such as stringified integers/booleans, legacy tool aliases, or slightly misnamed wrapper fields, before dispatching to the owning Rust crate. It also detects conflicting arguments and produces self-healing error messages when a call cannot be repaired safely.

### How do the 12 `params_json` groups work?

To keep the top-level `bs_run` schema flat and compact under `strict: true` JSON schema mode, domain-specific optional parameters can be passed inside `params_json` as a JSON string. The dispatcher validates the parsed object strictly against the target action's expected schema and rejects unknown or conflicting keys with clear diagnostics.

### What happens if an agent passes malformed JSON inside `params_json`?

The dispatcher rejects malformed JSON immediately with a structured `ErrorEnvelope` containing `code`, `message`, `did_you_mean`, and `expected_schema`. No partial network call or side effect executes when parameter parsing fails.

### What is `bs_run` `batch` and how many steps can it run?

The `batch` action executes a directed acyclic graph (DAG) of up to **32** steps (`MAX_BATCH_STEPS = 32`) in a single call. Independent steps run concurrently while dependent steps wait for upstream outputs referenced via `depends_on` and `$prev.<id>`.

### How many leaf actions are allowed inside `batch`?

**52** of the 53 canonical actions are allowed inside `batch` steps. Recursive `batch` inside `batch` is explicitly forbidden to prevent unbounded nesting, stack exhaustion, or amplification attacks.

### How does `$prev.<id>` interpolation work in `batch` DAGs?

Assign a unique `id` to an earlier step, declare it in a later step's `depends_on` list, and reference its output with `$prev.<id>`. Interpolation operates at the JSON AST level with proper JSON escaping so hostile web text returned by step 1 cannot inject arbitrary JSON keys or syntax into step 2.

### What prevents `batch` from leaking secrets or crossing trust boundaries?

`batch` enforces per-tool taint blocking (`is_taint_blocked_arg`): outputs derived from untrusted remote steps cannot be injected into local-path or sensitive parameters across `local.*`, `pkg.manifest`, `colors.from_image`, `design.lint`, `skill_search.{target,verify_pin}`, and `git.{target,subpath}`, including inside `params_json`. Secret scrubbing also strips sensitive credential patterns before returning aggregated step outputs.

### Why can't an untrusted `fetch` result feed into `local` inside a `batch` DAG?

Allowing remote webpage content to choose local filesystem paths creates a direct prompt-injection-to-file-exfiltration chain. Taint tracking blocks that dataflow unconditionally even if the server operator explicitly configured `allow_local_roots`.

### What is `MAX_CONCURRENT_PER_HOST` inside `batch` and `fetch_batch`?

`MAX_CONCURRENT_PER_HOST` is `2`. Even when a caller requests higher global `max_concurrency`, `bs` throttles simultaneous requests targeting the same hostname to avoid hammering origin servers or triggering instant `429` rate limits.

### What is the total timeout for a `batch` DAG execution?

`total_timeout_ms` defaults to `120_000` milliseconds (`2` minutes). That prevents a single stalled upstream host or long dependency chain from wedging an agent turn indefinitely.

### How large can `outputs_by_id` grow inside a `batch` run?

The in-memory `outputs_by_id` map is capped at `1 MiB` total. That keeps memory bounded under heavy 32-step DAGs while still preserving generous structured summaries for downstream `$prev.<id>` steps.

### What do `select` and `compact` do inside a `batch` step?

`select` extracts just the JSON fields you need from a step's result before passing them forward or returning them to the model, and `compact` trims verbose prose bodies. Combining both keeps 32-step research workflows fast and well inside token budgets.

### When should I use `search_batch` instead of `batch`?

Use `search_batch` when you simply want to run up to **5** independent search queries (`MAX_BATCH_QUERIES = 5`) in parallel and inspect ranked results together. Use `batch` when you need heterogeneous actions (like `search` → `fetch` → `extract` → `audit`) or `$prev.<id>` dependency chaining.

### When should I use `fetch_batch` instead of `batch`?

Use `fetch_batch` when you already have up to **8** concrete URLs (`MAX_BATCH_URLS = 8`) to download and extract in parallel under per-host concurrency limits. Use `batch` when URLs depend on an earlier step or mix multiple domains.

### Is `fetch_batch` exposed as its own CLI subcommand?

No, `fetch_batch` is an MCP `bs_run` action (and documented omission on the standalone CLI surface, where scripts typically invoke `bs fetch` in parallel or use `bs batch`). All 4 SDK parity matrices document this distinction explicitly.

### What is the default and maximum `limit` for `search`?

`DEFAULT_LIMIT` is `8` results and `MAX_LIMIT` is `20` results per query. Returning 8 tightly ranked results hits the sweet spot between recall and token efficiency for most coding and research queries.

### How long can a search snippet be before truncation?

`MAX_SNIPPET` is `500` characters, after which `bs` appends `"…"` cleanly at a character boundary. That keeps search lists scannable without losing the core sentence containing query terms.

### What are `MAX_MAP_URLS` and `MAX_MAP_TIMEOUT_MS` on `map`?

`MAX_MAP_URLS` is `100` discovered URLs per call and `MAX_MAP_TIMEOUT_MS` is `30_000` milliseconds (`30` seconds). Those defaults ensure site mapping returns structured sitemaps and link graphs swiftly without crawling entire domains forever.

### Does `bs_run` strip or preserve code fences when compacting Markdown?

`bs-core::compact.rs` tracks dynamic fence widths across all five fence scanners so code blocks are never sliced mid-fence in a way that corrupts downstream Markdown rendering. Info strings are sanitized to safe identifier characters (`[a-zA-Z0-9_+#.-]`, max 32 chars).

### How does `bs mcp` handle `no_fallbacks`?

When `no_fallbacks` is enabled on `McpConfig`, `bs` skips alternate link-preview user agents when an origin blocks the primary fetch attempt. Use it when you want strict single-strategy HTTP behavior in compliance-sensitive environments.

### Can `bs mcp` connect to an external WebSocket CDP endpoint?

`McpConfig` includes an optional `cdp_url` (`ws://` or `wss://`) for callers who explicitly supply their own browser DevTools endpoint. By default it is `None` and Beast Search runs 100% browser-free.

### What happens when `bs mcp` receives a malformed JSON-RPC message over stdio?

It returns a properly formatted JSON-RPC error object without crashing the server loop or corrupting subsequent requests on the same stdio stream. Stdout remains strictly reserved for valid JSON-RPC frames.

### How fast is `bs_run` tool-call dispatch overhead?

In the `v0.5.0` offline MCP benchmark (`200` sequential `bs_run` calls in `benchmarks/v0.5.0.json`), `bs mcp` completed initialize in `42.77 ms`, `tools/list` in `0.84 ms`, and served all `200` calls with `0.19 ms` median (`p50`) and `0.27 ms` `p95` latency at `11.83 MiB` RSS and `0` errors.

### How much idle RAM does `bs mcp` use?

After `initialize`, `bs mcp` holds roughly `10.86 MiB` RSS (`11.05 MiB` after `tools/list` and `11.83 MiB` after `200` offline `bs_run` calls). That is a tiny fraction of a typical Chromium-backed browser MCP server.

### Does `bs mcp` write anything to disk on `tools/list` or read-only `bs_run` calls?

No. `tools/list`, `status`, `help`, and read-only lookups avoid creating state files when absent on disk, honoring `readOnlyHint: true` and working inside `--read-only` Docker containers.

### What is `DEFAULT_LIMIT` vs `max_chars` when scraping very large HTML tables?

Large tables keep aligned Markdown pipe headers (`| --- |`), reject layout-only wrapper tables, handle multi-row `<thead>` headers, and cap oversized rowspans (`>200` chars) before applying `max_chars` or `budget_tokens`. That preserves tabular readability without wasting thousands of tokens on nested HTML filler.

### How does `bs mcp` prevent duplicate `bs_run` responses from overflowing stdio?

Every outbound body passes through `DEFAULT_MCP_MAX_CHARS` (`120_000` chars) plus `compact_output` compaction when callers omit explicit limits. If a caller explicitly needs more of a huge document, `PageCache` exposes deterministic character-offset continuation cursors.

### What is the difference between `BS_POLICY_PROFILE=read-only` and `readOnlyHint: true`?

`readOnlyHint: true` is the MCP protocol annotation describing `bs_run`'s non-mutating contract across all 53 actions. `BS_POLICY_PROFILE=read-only` goes one step further by disabling `watch`, `analytics`, and `local` completely so the agent cannot even inspect local files, watch history, or usage analytics.

### Can I disable a single noisy or unwanted action without listing the other 52?

Yes. Set `BS_DENY_ACTIONS=local,osint` (comma-separated) in your MCP server environment. Every other action stays available automatically because `deny_actions` overrides the default full profile.

### Can I expose only a tiny subset of actions to a specialized subagent?

Yes. Set `BS_ALLOW_ACTIONS=search,fetch,extract,docs` in that subagent's MCP server configuration. Only those four actions will execute; any other `action` returns a clean policy-denied `ErrorEnvelope`.

### How do `BS_ALLOW_ACTIONS` and `BS_DENY_ACTIONS` interact with `batch`?

Each step inside a `batch` DAG is checked individually against the active `ActionPolicy`. An agent cannot smuggle a denied action inside a `batch` step list to bypass startup restrictions.

### Does `bs_run` normalize legacy action names automatically?

Yes. `normalize_tool_name` maps legacy separators or hyphenated CLI spellings (such as `site-check` → `site_check` or `skill-search` → `skill_search`) to the canonical underscore action name cleanly.

### How do `recipes/*.json` relate to `batch` DAGs?

Every file in `recipes/` is a curated, reusable multi-step workflow blueprint you can execute directly with `bs` or adapt into a `bs_run` `batch` DAG call. Examples include `security-advisory-brief.json`, `founder-launch-scan.json`, and `paper-code-audit.json`.

### How do I run a Streamable HTTP MCP server safely on localhost?

Pass `bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"`. Always bind to `127.0.0.1` (not `0.0.0.0`) unless you explicitly place TLS termination and strong authentication in front of it.

### Does `bs mcp --http` accept requests without a matching bearer token when `--auth-token` is set?

No. Requests missing or mismatching the configured bearer token are rejected immediately before invoking any `bs_run` action.

### What happens if a `batch` step fails halfway through a 32-step DAG?

Depending on step dependencies, independent branches complete while downstream steps depending on the failed `id` report the upstream failure cleanly without silently swallowing errors. Each step preserves its own structured status and error envelope.

### How does `WorkLimiter` protect `bs mcp` from overload?

`WorkLimiter` bounds concurrent expensive operations inside the MCP server process so a burst of parallel tool calls cannot exhaust OS sockets, file descriptors, or memory.

### Are `bs_run` responses deterministic when reading offline sources?

Yes. Offline actions (`status`, `help`, `apis`, `free`, `fonts`, `colors`, `git`, `local`, and cached `PageCache` slices) produce stable structured outputs for identical inputs.

### Does `bs_run` support `extract` output format hints inside `fetch`?

Yes. Callers can request Markdown, text, or structured formats on `fetch` (or delegate directly to `extract`) and apply `css_selector` filtering directly against cached HTML snapshots.

### How can an agent verify whether an action's output was truncated?

Check the trailing pagination/truncation footer emitted outside the truncated body slice. When `PageCache` has more content remaining, the footer provides the exact next offset parameter to continue reading.

### Why does `bs mcp` include `onboarding_hint()` only when requested?

Keeping `show_onboarding_hint` opt-in prevents injecting repetitive welcome text into every automated CI or production agent session. When enabled on first run, it prints four concise options with zero key/OTP prompts and shows how to dismiss via `bs config set first_run_seen true`.

### How can I debug which exact `bs_run` action schema a client is seeing?

Invoke `bs mcp`, send a `tools/list` JSON-RPC request, and inspect the returned `inputSchema` object for `bs_run`. You can validate that schema offline anytime against `strict: true` JSON schema rules with standard Python `jsonschema`.

## 4. Todas as 53 Ações Canônicas

### What does the `search` action do?

The `search` action queries multiple public search engines without API keys and returns ranked, deduplicated results with titles, URLs, and concise snippets. It defaults to `8` results (`MAX_LIMIT = 20`) and caps snippets at `500` characters so responses stay tight inside agent context windows.

### Which parameters and filters work with `search`?

You pass `query` along with optional `limit`, `text_only`, `max_chars`, `budget_tokens`, and `wrap_untrusted`, plus domain filters (via `params_json`) such as recency, language, or site scoping. When `SessionDedup` is active inside MCP, repeated queries automatically suppress URLs already surfaced earlier in the session.

### How does `search` handle empty results, rate limits, or offline mode?

If one upstream engine returns `429 Retry-After` or a soft block, `search` falls back to healthy sibling engines instead of failing immediately. Under `BS_OFFLINE=1`, it returns a clean offline error envelope rather than hanging on network sockets.

### What does the `search_batch` action do?

`search_batch` executes up to `5` independent search queries (`MAX_BATCH_QUERIES = 5`) in parallel and aggregates their ranked results under a single MCP call. It saves round trips when you need multi-angle coverage of a topic (for example docs, issues, and changelogs at once).

### When should I choose `search_batch` over `batch`?

Use `search_batch` whenever every step is just an independent web search query with no dependency between results. Switch to `batch` if later steps must fetch URLs discovered by earlier searches using `$prev.<id>`.

### What does the `fetch` action do?

`fetch` downloads a target HTTP/HTTPS URL using TLS impersonation and SSRF-safe `PinnedResolver` DNS pinning, then returns clean Markdown, plain text, or raw HTML. It respects redirects safely by stripping sensitive headers across cross-origin hops and re-checking every hop against blocked private/metadata CIDRs.

### How does `fetch` interact with `PageCache` and `css_selector`?

Fetched pages are stored inside `PageCache` and paginated in UTF-8-safe `40_000`-character slices with a deterministic `snapshot_hash`. Passing `css_selector` hits `PageCache` directly so you can query different DOM sections of the same page without re-fetching it over the network.

### What happens when `fetch` encounters a blocked or private IP address?

`bs-core::ssrf` rejects loopback, RFC 1918 private networks, link-local metadata endpoints (including `168.63.129.16/32`), reserved documentation ranges (`3fff::/20`, `2001:20::/28`), and IPv4-mapped IPv6 bypasses. It returns an explicit SSRF error envelope before opening a socket to the blocked destination.

### What does the `fetch_batch` action do?

`fetch_batch` retrieves up to `8` URLs (`MAX_BATCH_URLS = 8`) concurrently inside one `bs_run` call while enforcing `MAX_CONCURRENT_PER_HOST = 2`. Each entry reports its own extracted body or error envelope so a single slow or `404` page does not discard the other seven results.

### Why is `fetch_batch` bounded to 8 URLs and 2 concurrent requests per host?

Capping batch size and per-host concurrency protects both your local file descriptor budget and remote origin servers from accidental request storms. It also keeps combined responses manageable inside `DEFAULT_MCP_MAX_CHARS`.

### What does the `extract` action do?

`extract` converts HTML pages, JSON, XML, CSV, TOML, YAML, and text-layer PDFs into clean Markdown or structured data using pure-Rust deterministic parsers. It runs a single readability pruning engine (`dom_smoothie` integrated with `prune.rs`), preserves code-fence integrity, and supports `jaq-core` JSON slicing.

### What does `extract --mode structured` return?

Passing `--mode structured` extracts structured metadata, `JSON-LD`, Open Graph/Twitter cards, tables, hydration blobs, and confidence-scored fields (`0.0..1.0`). It works identically offline on local content or inline HTML snapshots with zero neural extraction downloads.

### How does `extract` handle `jaq` expressions safely?

`jaq-core`/`jaq-std`/`jaq-json` evaluation enforces a strict AST allowlist that bans unbounded loops (`while`, `until`, `repeat`), recursion bombs, and I/O functions. Input sizes, output counts, and output bytes are capped so malicious expressions cannot hang or exhaust memory.

### What does the `map` action do?

`map` discovers a site's URL hierarchy by combining sitemaps, `robots.txt` hints, and bounded link traversal up to `MAX_MAP_URLS = 100` within `MAX_MAP_TIMEOUT_MS = 30_000`. It normalizes URLs aggressively to skip tracking parameters and crawler traps while recognizing `AGENTS.md` files when present.

### Does `map` enforce SSRF checks on discovered redirect targets?

Yes. Every sitemap fetch and redirect hop passes through `PinnedResolver` and URL normalization before entering the crawl frontier, ensuring a hostile sitemap cannot trick `bs` into probing internal host addresses.

### What does the `research` action do?

`research` orchestrates a structured, cited brief across multiple corroborated web queries using hybrid BM25F and reciprocal-rank fusion (RRF), MinHash deduplication, and token-aware packing. It prioritizes primary, recent, and consistent claims rather than echoing a single low-quality blog post.

### How does `research` handle `--budget-tokens` and `--offline`?

Passing `--budget-tokens` packs the highest-value evidence using head-middle-tail preservation and block-scoped `source_refs` so citations stay intact under tight limits. Under `--offline`, `research` works strictly over already-cached or supplied sources with zero outbound network traffic.

### What makes `research` different from a single `search` call?

`search` returns a flat list of links and snippets for one query. `research` expands angles, deduplicates near-identical pages, checks cross-source consensus, strips boilerplate noise, and synthesizes a citation-backed research packet ready for immediate reasoning.

### What does the `batch` action do?

`batch` executes up to `32` workflow steps as a DAG with `id`, `depends_on`, `$prev.<id>` JSON-escaped interpolation, `select`, and `compact`. Independent steps run in parallel within `MAX_CONCURRENT_PER_HOST = 2` and a `120_000 ms` total timeout.

### Can `batch` call itself recursively?

No. Recursive `batch` is excluded from the `52` allowed leaf actions in `BS_RUN_BATCH_ACTIONS`. Calling `batch` inside a `batch` step returns a clean validation error immediately.

### Does `batch` respect `allow_local_roots` and taint blocking?

Yes. Outputs from remote steps are tainted so they cannot be interpolated into local-path arguments (`local.*`, `pkg.manifest`, `colors.from_image`, `design.lint`, `skill_search.{target,verify_pin}`, `git.{target,subpath}`). Every step is also checked independently against `ActionPolicy`.

### What does the `git` action do?

`git` inspects repositories locally or via public metadata for architecture anatomy, PageRank file importance, ADR hints, semantic entity diffs (`skeleton.rs`, zero C FFI), commit history queries (`--since`, `--author`, `--path`), and `estimated_tokens_saved` receipts. It also surfaces `AGENTS.md` and changelog/SemVer guideline checks.

### Is `git` gated by `allow_local_roots` in MCP mode?

Yes. `ingest`, `diagram`, and `wiki` all validate local paths against `allow_local_roots` with zero `.exists()` oracle leaks when a path lies outside allowed roots. By default (`allow_local_roots = []`), local repository inspection is denied cleanly in MCP mode until opted in.

### How does `git` handle redaction and missing authors?

`git` redacts detected secrets by default unless explicitly overridden via CLI (`--no-redact`), and handles `author: null` commits defensively without panicking.

### What does the `docs` action do?

`docs` fetches up-to-date framework, library, language, and API documentation from official registries and live doc indexes without relying on stale model training cutoffs. It extracts concise Markdown snippets and code examples tailored to the query.

### Which offline or curated references complement live `docs` lookups?

Alongside live sources, `docs` integrates patterns and metadata for developer documentation ecosystems including `tldr-pages` style concise examples, browser compatibility metadata, and standard library references. Every external fetch obeys SSRF checks (`PinnedResolver`).

### What happens if `docs` cannot find an exact package match?

It returns clean candidate suggestions and self-healing `did_you_mean` hints rather than fabricating nonexistent API signatures.

### What does the `pkg` action do?

`pkg` checks software package metadata, licenses, outdated/security signals, and policy compliance across ecosystems. On the CLI it supports `--sbom`, `--policy`, `--allow-copyleft`, and `--lint-actions` checks for repository supply-chain hygiene.

### Why is `pkg` `manifest` blocked when `allow_local_roots` is empty?

Reading a local manifest file (`package.json`, `Cargo.toml`, `pyproject.toml`) touches the host filesystem, so MCP mode enforces `allow_local_roots` and taint blocking identically to `local`.

### Does `pkg` work cleanly offline for local manifest inspection?

Yes, when `allow_local_roots` includes the project directory, static manifest and license policy checks execute offline without calling external registries.

### What does the `dataset` action do?

`dataset` searches open datasets across public portals with cross-source reranking, license visibility, preview snippets, and heuristic quality checks inspired by modern data-catalog metadata schemas (owner, schema fields, freshness).

### Does `dataset` download massive multi-gigabyte training files automatically?

No. `dataset` stays read-only and metadata-first, it surfaces URLs, licenses, schemas, and compact previews so you decide explicitly whether and where to download full files.

### What does the `apis` action do?

`apis` searches curated public API directories covering thousands of endpoints with auth requirements, HTTPS status, CORS hints, and category filtering. It operates fast and read-only using local catalog data so discovery costs zero network latency.

### Can `apis` help find zero-key APIs for prototyping?

Yes. You can filter directly for APIs requiring no API key (`auth: none`) to assemble zero-cost starter stacks rapidly for scripts, agents, or hackathons.

### What does the `free` action do?

`free` browses curated free-tier developer tools, hosting providers, databases, CI services, and open-source alternatives. It helps teams build zero-cost architectures without digging through outdated pricing blog posts.

### Does `free` work offline without internet access?

Yes. Because it queries curated bundled catalogs, `free` works instantaneously offline and produces deterministic structured output.

### What does the `ui` action do?

`ui` searches curated UI component libraries, theme presets, layout patterns, and conversion-focused design building blocks. It helps agents and developers pick accessible, cohesive component recipes before writing frontend code.

### Is `ui` read-only and offline-capable?

Yes. It queries bundled design catalogs locally without writing files into your project or making outbound network requests.

### What does the `fonts` action do?

`fonts` explores open-source typography pairings, variable font metadata, and fluid CSS type-scale recommendations. It focuses strictly on permissively licensed web fonts ready for immediate production use.

### Does `fonts` download font binaries onto my machine?

No. `fonts` returns metadata, CSS `@import`/pairing hints, and scale ratios without writing `.woff2` or `.ttf` files to disk.

### What does the `colors` action do?

`colors` generates accessible color palettes, verifies WCAG contrast ratios, and computes harmonious shade scales. It supports color inspection and palette checks strictly locally.

### Why is `colors` `from_image` gated by `allow_local_roots`?

Because `from_image` reads an image file path from disk, MCP mode validates that path against `allow_local_roots` and blocks untrusted `$prev` taint injection from `batch`.

### What does the `design` action do?

`design` captures spacing, color tokens, typography hierarchy, and design-system signals from live sites or lints local design-token inputs into structured specs. It bridges design audits and Tailwind/CSS token authoring cleanly.

### How is `design` `lint` secured in MCP mode?

When linting a local file path, `design` enforces `allow_local_roots` and `batch` taint blocking so remote URL content cannot probe arbitrary local files.

### Does `design` require headless Chromium?

No. It inspects fetched HTML/CSS directly in pure safe Rust, avoiding browser startup latency and gigabyte-scale memory usage.

### What does the `audit` action do?

`audit` performs SEO, GEO (generative-engine optimization), AEO (answer-engine optimization), accessibility, keyword-gap, and static security checklist audits on web pages and site structures. On the CLI, `--format sarif` exports standard SARIF JSON via `serde-sarif`.

### Does `audit` include passive front-end and API security checklist rules?

Yes. Its catalog incorporates structured rules for Schema.org/GEO readiness, HTML/meta best practices, accessibility hints, and common API security anti-patterns without sending destructive payloads.

### Is `audit` safe to run against sites you don't own?

Yes. `audit` is strictly passive, it reads public HTML, headers, and metadata just like a normal browser or crawler and never executes exploit attempts or active fuzzing.

### What does the `news` action do?

`news` aggregates streaming RSS, Atom, and JSON feeds using pure-Rust `quick-xml` (DTD/entity-rejected, depth `<= 16`) and `feed-rs`, plus trend summaries and curated news feed lists. It replaces the legacy `bs-news` crate inside `bs-social::news`.

### How does `news` cap OPML feed fan-out?

OPML loading uses streaming lazy indexing and caps queries at `25` feeds (`truncated_feed_cap: 25`) while marking fallback URLs explicitly (`url_is_fallback: true`). That prevents a giant OPML catalog from stalling a single search call.

### Is `news` safe against XML entity expansion (billion-laughs) bombs?

Yes. `quick-xml` parsing explicitly rejects `Event::DocType`, blocks entity expansion, and enforces a strict nesting depth ceiling (`<= 16`) across every feed and OPML source.

### What does the `reddit` action do?

`reddit` retrieves public Reddit posts, threads, and comment discussions using concurrent fallback cascades (`MAX_CONCURRENT_PER_HOST = 2`). It distinguishes cleanly between an empty result list (`[]`) and a failed/blocked fetch (`None`).

### Does `reddit` require Reddit API keys?

No mandatory API key is required for public read paths. If an endpoint throttles or blocks an unauthenticated request, `reddit` cascades through permitted public fallback routes and surfaces an honest error envelope if all routes are gated.

### How does `reddit` handle very long comment threads?

It deduplicates typed `Comment` entries, keeps the highest-signal body and nested comments, and respects `budget_tokens` and `max_chars` so massive megathreads never overflow agent context.

### What does the `youtube` action do?

`youtube` fetches public video metadata, `oEmbed` info, chapters, `heatMarkers`, Shorts/embed/live ID normalization, and caption tracks without running a headless browser. Caption URLs are redacted in debug logs via Rust `1.101` `field_with` formatting.

### What happens when a YouTube video requires authentication or a PO token?

Instead of failing silently or attempting to bypass anti-bot gates, `youtube` reports explicit status flags such as `auth_or_challenge_gated` or `potoken_required` so callers know immediately why captions or metadata were unavailable.

### Does `youtube` download video or audio media files automatically?

No. The `youtube` action stays metadata- and transcript-first in MCP mode; any optional media-sidecar workflow is strictly opt-in on the CLI and outside default read-only calls.

### What does the `social` action do?

`social` reads public conversations across open microblog and federated platforms such as Bluesky, Mastodon, Lemmy, PieFed, Mbin, Misskey, and public Telegram `/s/` channels. It normalizes posts into a consistent schema for cross-platform monitoring.

### Does `social` ever bypass login walls or private accounts?

No. Public endpoints work zero-key, and gated platforms return honest gated/auth-required statuses unless the user has explicitly configured an optional manual burner session via `bs auth`.

### What does the `doomscroll` action do?

`doomscroll` produces a fast, high-signal pulse summary across recent public tech, social, and community discussions for a topic. It deduplicates cross-posted links and ranks emerging themes without requiring LLM synthesis.

### How does `doomscroll` avoid returning noisy off-topic spam?

It pairs multi-source freshness filtering with URL normalization, domain diversity caps, and compact snippet truncation so you get a crisp overview in one call.

### What does the `intent` action do?

`intent` identifies buyer-intent discussions, feature complaints, pain points, and product comparisons across public forums and communities using deterministic sentiment and intent signals (`BuyingIntent`). It is useful for product validation and competitive research.

### Does `intent` work well for finding open-source alternatives?

Yes. It pairs cleanly with the curated open-source alternatives index and community complaint signals to surface what users dislike about a tool and which alternatives they recommend.

### What does the `communities` action do?

`communities` discovers active public communities, forums, subreddits, and public servers relevant to a niche or keyword. It returns concise descriptions, activity signals, and direct URLs.

### Are `communities` results guaranteed to be public and read-only?

Yes. `communities` indexes only publicly discoverable community directories and metadata, never joining servers, posting messages, or touching private invite-only groups.

### What does the `media` action do?

`media` searches permissively licensed free stock photos, videos, vectors, and icons for websites, slides, and prototypes. Every result preserves attribution/source metadata so you can verify usage rights before shipping an asset.

### Does `media` write image or video files to disk in MCP mode?

No. It returns structured metadata, dimensions, license notes, and URLs strictly read-only.

### What does the `music` action do?

`music` searches open/public music tracks, lyrics references, internet radio stations, and free sound effects (SFX) across curated sources. It returns metadata and source links without downloading audio files automatically.

### Are `music` results licensed for commercial use automatically?

No. Because licenses vary by track and provider (for example CC0, CC-BY, or preview-only), always check the returned license/attribution link before embedding audio in a commercial release.

### What does the `papers` action do?

`papers` searches academic preprints and scholarly indexes including arXiv, bioRxiv, medRxiv, Crossref, and OpenAlex, returning abstracts, authors, DOIs, and provenance links. It supports clean citation export helpers such as BibTeX and RIS.

### How does `papers` deduplicate preprints and published journal versions?

It normalizes DOIs, titles, and author lists across sources so a preprint and its corresponding Crossref record don't consume duplicate result slots in a tight token budget.

### What does the `papers` action do when a paper is paywalled?

It returns official metadata, abstract, DOI, and open-access links (when available) honestly, never attempting to bypass publisher paywalls or login walls.

### What does the `patents` action do?

`patents` searches public patent records and metadata for prior-art scanning, assignee lookups, and filing timelines. It returns clean structured summaries and canonical source URLs without needing proprietary patent-database subscriptions.

### Does `patents` provide legal freedom-to-operate advice?

No. `patents` surfaces public research records only; always consult qualified patent counsel before making infringement or clearance decisions.

### What does the `books` action do?

`books` searches public book catalogs and open-library style metadata for titles, authors, ISBNs, publication years, and open-access previews. It stays concise and metadata-first inside agent workflows.

### Does `books` download copyrighted full-text ebooks?

No. It strictly returns bibliographic metadata, identifiers, and legitimate public or open-access links.

### What does the `academia` action do?

`academia` discovers universities, research institutions (via ROR), scholarships, entrance exams, exchange programs, and open-access journals (DOAJ/OpenAIRE). It is handy for prospective students, researchers, and grant planners comparing programs globally.

### Are `academia` sources verified as public and zero-key?

Yes. All default `academia` endpoints rely on open public registries and curated catalogs with no paid API keys required.

### What does the `jobs` action do?

`jobs` searches live public job boards using pure-Rust ATS parsers (including `quick-xml` XML feeds, JSON-LD job postings, and multi-board slug catalogs), zero-LLM facets, and `bs jobs --analyze` summary breakdowns.

### How does `jobs` keep ATS board queries fast and bounded?

It loads board slugs lazily from verified catalogs and `sources/ats.toml`, caps per-host concurrency, and rejects DTD/entity bombs in XML feeds like `workable.xml`.

### Does `jobs` apply to jobs or store resumes?

No. `jobs` is strictly read-only public listing discovery; it never submits applications, creates accounts, or handles personal resumes.

### What does the `startups` action do?

`startups` tracks new product launches, public startup directories, launch platforms, and early-stage company profiles using curated `sources/startup-directories.toml` definitions.

### Does `startups` require a paid crunch-style database subscription?

No. It queries public directories, launch feeds, and open metadata sources directly with zero mandatory API keys.

### What does the `investors` action do?

`investors` looks up public investor listings, VC/angel focus areas, and public regulatory filings so founders can research relevant thesis matches without scraping private contact databases.

### Is `investors` compliant with read-only public-data rules?

Yes. It surfaces only publicly published firm profiles, filings, and directories, never bypassing login gates or guessing private personal email addresses.

### What does the `sponsors` action do?

`sponsors` discovers active event, newsletter, open-source, and conference sponsors along with public sponsorship pages and past sponsor rosters. It helps organizers identify realistic partner leads efficiently.

### Does `sponsors` automate outbound cold emails?

No. It is strictly read-only discovery; any outreach happens outside Beast Search using your own reviewed workflow.

### What does the `maps` action do?

`maps` performs public local place and business discovery with location details, categories, and website checks (such as `--missing-website` on the CLI for spotting local businesses without a listed site).

### Does `maps` require proprietary mapping API billing keys?

No. Default `maps` queries use open public geographic/place sources so local discovery works immediately zero-key.

### What does the `visas` action do?

`visas` retrieves travel and visa requirement references prioritizing official government pages (`is_official_gov_url`). It highlights authoritative embassy and immigration links ahead of secondary blog summaries.

### Should you rely on `visas` alone before booking international travel?

No. Visa rules change frequently; use `visas` to jump straight to official government portals and always confirm final entry requirements with the destination embassy or airline.

### What does the `shop` action do?

`shop` compares public product listings across regions with currency-adjusted pricing, availability signals, and gated-marketplace detection (`detect_gated_marketplace`). It also supports specialized electronics part lookups via public search sources.

### How does `shop` handle marketplaces with anti-bot challenges?

Instead of trying to bypass anti-bot protections, `detect_gated_marketplace` flags gated pages cleanly and focuses on open, readable product listings and metadata feeds.

### Does `shop` place orders or store payment credentials?

No. `shop` is strictly read-only price and product research, it never accesses checkout flows, carts, or credit cards.

### What does the `deals` action do?

`deals` finds public discounts, promotions, and price drops while filtering out low-trust coupon farms via `BLOCKED_COUPON_FARM_DOMAINS`. On the CLI you can bound results with flags like `--max-price`.

### Why does `deals` block known coupon-farm domains?

Coupon-farm sites flood search results with expired or fabricated promo codes that waste context tokens. Filtering them out surfaces higher-signal retailer pages and community-verified discounts instead.

### What does the `watch` action do?

`watch` tracks changes on watched URLs, prices, restock states, and JSONPath/CSS page diffs using `WatchStateStore`. On the CLI it supports multi-rule expressions; in MCP `bs_run` mode it inspects watch status read-only.

### How does `WatchStateStore` avoid file-corruption races on Windows?

`WatchStateStore::save()` writes to a unique PID/sequence-scoped temporary file instead of a fixed `.tmp` name and applies Windows rename retry backoff so concurrent updates or antivirus scans don't corrupt state.

### Is `watch` disabled under `BS_POLICY_PROFILE=read-only`?

Yes. Even though `bs_run` `watch` only reads existing watch state, setting `BS_POLICY_PROFILE=read-only` excludes `watch`, `analytics`, and `local` entirely for minimal-surface deployments.

### What does the `prospects` action do?

`prospects` surfaces ethical public B2B/B2C company signals, buying intent, and public directory leads defined in `sources/leads.toml`. It focuses on public company activity rather than invasive personal profiling.

### Does `prospects` still support its domain-level `--mode` flag?

Yes. Only the obsolete MCP server-exposure `--mode` flag was removed in `v0.5.0`. Domain-level flags inside `prospects` remain supported and unaffected.

### What does the `safety` action do?

`safety` checks global consumer recalls, drug labels, pricing references, and food-safety alerts across `26` curated public sources configured in `sources/safety.toml`. It is designed for rapid consumer, parent, and compliance spot-checks.

### How does `safety` handle cached `200 OK` HTML error pages?

`bs-social::safety` guards against deceptive soft-404 and cached-`200-OK` HTML error pages returned by government portals so broken responses aren't misread as clean "no recall found" results.

### Does `safety` replace medical or regulatory advice?

No. It aggregates public official recall and labeling feeds for informational verification; consult a healthcare professional or official agency notice for urgent safety decisions.

### What does the `legal` action do?

`legal` searches official legislation, regulations, and public case law across `7` jurisdictions using `sources/legal.toml` (including EUR-Lex SPARQL and structured HUDOC JSON endpoints). It returns direct statutory/case citations and links.

### Does `legal` fabricate case citations or legal summaries?

No. Every result comes directly from retrieved public legal endpoints and preserves canonical URLs and identifiers so you can verify exact text independently.

### Is `legal` a substitute for a licensed attorney?

No. Use `legal` for fast primary-source discovery and citation lookup, never as formal legal advice.

### What is the `markets` (`#53`) action added in `v0.5.0`?

`markets` is the 53rd canonical `bs_run` action introduced in `v0.5.0`. It provides read-only global macro, central-bank, trade, SEC filing, equity identifier, crypto/DeFi, prediction-market, and sanctions-list lookups across `48–70+` countries and `6` continents using `sources/{finance,markets,trade}.toml`.

### Which flags and special upstream quirks does `markets` handle?

On the CLI, `bs markets` accepts `--country`, `--category`, `--limit`, and `--offline`. Underneath, it handles real-world upstream quirks such as `BNM` `Accept` headers, `BCRP` `text/html` replies, `CBR` `windows-1251` decoding, `PortWatch` HTTP-`200` rate-limit payloads, `SEC EDGAR` User-Agent/10 req/s rules, and streaming sanctions lists (`OFAC`, `UN SC`, `UK FCDO`).

### Why does every `markets` response include a disclaimer?

Because `markets` exposes financial, macro, crypto, and sanctions reference data, it enforces read-only execution and appends a mandatory informational disclaimer stating that outputs are public data lookups, not financial or investment advice.

### What does the `osint` action do?

`osint` runs passive public identity and infrastructure lookups across handles, domains, RDAP, certificate transparency logs, passive DNS, BGP/ASN metadata, Wayback snapshots, and IOC/hash classification (`lemmeknow` patterns). It stays strictly passive and non-destructive.

### Does `osint` bundle third-party username rule lists directly into the binary?

No. Massive community rule sets are loaded dynamically as Tier-B runtime packs via `bs sources sync` with SHA-256 verification and clean `--offline` fallback, keeping the core binary compact and licensing clean.

### Does `osint` include secret detection without leaking real secrets?

Yes. Static secret rules inspired by baseline allowlist scanners flag accidental credential patterns safely in `redact.rs` and security reports without echoing raw secret values back in debug logs.

### What does the `vuln` action do?

`vuln` queries vulnerability and advisory feeds including NVD 2.0 (with CVSS v4.0 support), CISA KEV, EPSS, OSV, GHSA, CIRCL, ENISA EUVD, `deps.dev`, and `endoflife.date`. On the CLI it supports `--sbom-file` to correlate project dependencies against known CVEs.

### How does `vuln` prioritize critical vulnerabilities?

By combining CVSS severity with CISA KEV (known exploited) flags and EPSS exploitation probability scores, `vuln` helps teams triage actively exploited flaws ahead of low-risk theoretical advisories.

### Does `vuln` exploit or actively scan target servers?

No. It is strictly read-only advisory and SBOM correlation over public vulnerability databases.

### What does the `site_check` action do?

`site_check` inspects a website passively for HTTP security headers, TLS details, DoH DNS records, privacy/tracker signals (using runtime-cached URL-cleaning rules), and public threat blocklists configured in `sources/threat_feeds.toml` (capped at `16 MiB`).

### Does `site_check` stay passive and safe against untrusted URLs?

Yes. Every outbound check obeys `PinnedResolver` SSRF protection, linear non-ReDoS regex matching, and disabled redirect-unwrapping where needed so hostile targets cannot hijack the scanner.

### What does the `skill_search` action do?

`skill_search` discovers AI agent skills and MCP servers across `20+` public registries and inspects them passively for risky permissions, suspicious scripts, or tampering before installation.

### Does `skill_search` write pin files unexpectedly in MCP mode?

No. In `v0.5.0`, MCP `skill_search` honors `readOnlyHint: true` and refuses unexpected disk writes. Local targets (`verify_pin`, `LocalDir`, `ZipArchive`, `McpJson` via `target`) are also strictly gated by `allow_local_roots` and `batch` taint blocking.

### Why should I inspect a skill with `skill_search` before installing it?

Third-party agent skills execute instructions and sometimes shell commands inside your coding environment. Static inspection catches obfuscated payloads, broad filesystem assumptions, and unexpected external endpoints before they reach your IDE.

### What does the `local` action do?

`local` searches and inspects files on disk using pure-Rust `grep-searcher` and `grep-regex`, `tantivy` `0.27` indexing, file metadata/EXIF/XMP/ICC `--props`, duplicate detection, offline volume snapshots, IOC `--scan`, and local AI session history inspection (`sessions=true`).

### Why is `local` disabled by default in MCP mode?

Because `allow_local_roots` defaults to `[]` (empty), every `local` MCP call, including `props`, `scan`, and `sessions`, fails closed with `LOCAL_ROOT_DENIED` until the host operator explicitly permits specific directories. Even inside allowed roots, sensitive OS/credential paths and Windows 8.3 bypasses remain blocked.

### Does `local` pull in BoringSSL or networking dependencies?

No. `bs-local` stays intentionally free of `wreq`/BoringSSL so local filesystem search remains compact, fast, and strictly offline.

### What does the `analytics` action do?

`analytics` inspects local command/tool usage counts, latencies, and retention status stored in `redb` with CSPRNG-rotated daily salts, `HMAC-SHA256` hashing, and a 90-day TTL. In MCP `bs_run` mode, `analytics` is strictly read-only.

### Does `analytics` create a database file if none exists?

No. Read-only `analytics` checks avoid creating `redb` files when absent on disk, keeping `--read-only` Docker containers and fresh installs spotless.

### What does the `status` action do?

`status` returns a compact offline health snapshot matching `bs status --json`, including binary version, canonical data/cache paths, Tier-A/Tier-B pack verification status, `redb` availability, and the **7-field `RuntimeAssetsStatus`** (`probe_runtime_assets_status`).

### Does `status` make any network requests?

No. `status` runs strictly offline in ~34 ms median (`benchmarks/v0.5.0.json`) and never prints secrets or auth tokens.

### What does the `help` action do?

`help` returns a compact discovery card (`<350` tokens) describing either the `bs_run` action catalog or the exact parameters and minimal example for one requested action.

### Why should agents call `action="help"` instead of guessing parameters?

Calling `help` costs fewer tokens than retrying a malformed call and guarantees the agent sees the exact canonical parameter names, `params_json` keys, and read-only constraints for the current `v0.5.0` binary.

## 5. Segurança, SSRF, Privacidade e bs auth

### How does Beast Search enforce memory safety across the workspace?

Every single one of the 14 library crate roots plus `bs-cli/src/main.rs` declares `#![forbid(unsafe_code)]`, reinforced by `[workspace.lints.rust] unsafe_code = "forbid"` in `Cargo.toml`. That eliminates raw-pointer UB inside Beast Search's own code and keeps the project auditable under Edition 2024 and MSRV `1.101`.

### What is `trim-paths = "object"` in the release profile and why does it matter?

Beast Search builds release binaries with Rust `1.101.0` and `trim-paths = "object"` inside `[profile.release]`. Stripping local build-directory paths from object files prevents host usernames or absolute workspace paths from leaking into shipped binaries and improves build reproducibility.

### How does the SSRF guard protect outbound HTTP requests?

Only `http://` and `https://` schemes are accepted for outbound fetches, and `bs_core::ssrf` rejects loopback, private, link-local, CGNAT, unique-local IPv6, IPv4-mapped IPv6, NAT64, 6to4, and cloud metadata ranges. Every URL is validated before a socket opens so internal network resources stay unreachable even when a query or page supplies an adversarial link.

### Does Beast Search defend against DNS rebinding attacks?

Yes. DNS answers are resolved and checked prior to connection, and the validated IP addresses are pinned directly to the HTTP client connection. If a hostname mixes public and private addresses, the request is rejected outright rather than racing a second DNS lookup.

### How are HTTP redirects validated against SSRF?

Each redirect hop is intercepted and re-run through the same scheme, hostname, and pinned-IP checks as the initial URL. Redirect chains are also capped at `MAX_REDIRECTS = 5`, stopping infinite redirect loops and cross-boundary hops toward loopback or metadata endpoints.

### Are webhook destinations in `bs-sdk` also checked for SSRF?

Yes. `WebhookHook` calls `bs_core::ssrf::validate_url` before invoking its `WebhookTransport`, and `bs_core::ssrf::is_public_ip` is shared across both CLI/MCP fetching and SDK webhook delivery. That keeps outbound hook notifications from being abused to probe internal services.

### What IPv6 transition ranges does the SSRF filter block?

Beyond standard loopback (`::1`) and unique-local (`fc00::/7`), the filter inspects IPv4-mapped IPv6 addresses (`::ffff:0:0/96`), NAT64 (`64:ff9b::/96`), and 6to4 prefixes (`2002::/16`). Embedded IPv4 addresses are extracted and validated against the full IPv4 blocklist so encoded private targets cannot slip past.

### Why are non-HTTP schemes like `file://`, `gopher://`, and `data:` rejected?

Allowing arbitrary schemes turns a web-search or fetch tool into a local file reader or protocol smuggler. Restricting network fetchers strictly to `http://` and `https://` keeps remote retrieval cleanly separated from local filesystem actions.

### How does `allow_local_roots = []` work by default?

By default, the MCP server ships with an empty `allow_local_roots` list, meaning every local-path MCP action fails closed with `LOCAL_ROOT_DENIED`. Nothing in your filesystem is readable through `bs_run` until you explicitly allowlist specific directories in configuration.

### Which MCP actions are gated by `allow_local_roots`?

Every local-path branch is gated uniformly: `local` (including `props`, `scan`, and `sessions`), `git` (`ingest`, `diagram`, `wiki`), `skill_search` (`target`, `verify_pin`), `pkg.manifest`, `colors.from_image`, and `design.lint`. No hidden fallback bypasses the allowlist check, and `git` avoids exposing `.exists()` side-channel oracles on denied paths.

### What does per-tool taint blocking in `batch` prevent?

When a `batch` DAG mixes untrusted web fetches with downstream actions, per-tool taint checks block indirect local-path arguments (`manifest`, `from_image`, `verify_pin`, `local_dir`, `zip`, `mcp_json`, `lint`, `target`, `subpath`, `props`, `scan`) from receiving tainted inputs. That stops prompt-injected web content from pivoting into local file inspection inside the same DAG.

### Which sensitive filenames and directories are always denied?

Even inside an allowlisted directory, a strict denylist blocks `.git`, `.ssh`, `.env*`, and common credential stores with `SENSITIVE_PATH_DENIED`. Path checks also canonicalize targets and defend against symlink loops, NTFS alternate data streams (ADS), and TOCTOU swaps.

### How does Beast Search handle symlink escapes on Windows and Unix?

Local path guards resolve symlinks and verify that the canonical destination still resides inside an explicitly configured root in `allow_local_roots`. Links pointing outside the root, or chains that loop back on themselves, are rejected before opening file contents.

### Are NTFS alternate data streams (ADS) blocked on Windows?

Yes. Local path validators reject Windows NTFS alternate data stream syntax (such as `file.txt:stream`) so callers cannot smuggle hidden stream reads or bypass extension-based denylist rules on NTFS volumes.

### Why does Beast Search include a QuickJS-NG sandbox for challenges?

Certain public web pages return lightweight JavaScript verification challenges before serving HTML. Running those challenges inside an isolated QuickJS-NG runtime lets `bs` resolve supported checks cleanly without launching a heavy browser process or exposing the host machine.

### What resource limits confine the QuickJS-NG challenge sandbox?

The embedded QuickJS-NG engine runs with a `16 MiB` heap cap, a `256 KiB` stack limit, and a hard `5 s` interrupt timeout. It has zero access to the filesystem, network sockets, child processes, or host environment variables.

### How does `--wrap-untrusted` mitigate prompt injection?

Enabling `--wrap-untrusted` encloses fetched web text in explicit untrusted-data boundary delimiters and neutralizes delimiter-escape sequences inside the remote content. Downstream language agents can distinguish tool instructions from third-party webpage prose far more reliably.

### Should I keep `wrap_untrusted: true` enabled in agent configurations?

Yes, keeping `wrap_untrusted: true` as the default in `bs_run` requests is strongly recommended whenever fetched pages enter an agent context window. It adds minimal token overhead while providing a clear structural defense against indirect prompt injection.

### How does Beast Search cap HTTP gzip and deflate decompression?

Streaming HTTP responses cap gzip decompression at `64 MiB` so a tiny compressed payload (decompression bomb) cannot exhaust host memory. When a remote server exceeds that ceiling, decoding stops immediately and returns a structured size-limit error.

### What protects `bs skill-search` when inspecting zip archives?

Zip inspection enforces a `16 MiB` uncompressed extraction cap alongside strict rejection of path traversal (`..`), absolute paths, and Windows drive-letter entries. Suspicious archives fail before writing extracted files or parsing oversized payloads.

### How are PNG and image payloads protected in `bs colors --from-image`?

Color extraction reads image payloads under a `32 MiB` inflate guard and checks for truncated `FDICT` zlib headers. That keeps malformed or maliciously crafted images from pinning CPU or memory during palette analysis.

### What size limits apply when verifying and unpacking `bs update` archives?

Self-update enforces a `16 KiB` cap on downloaded `.sha256` checksum files and a `128 MiB` extraction cap on release tarballs and zip archives. Digests are checked before performing an atomic binary swap so corrupted or truncated updates never replace your working executable.

### How does `quick-xml` guard against XML entity attacks?

Beast Search uses streaming `quick-xml` with `overlapped-lists` disabled and explicitly rejects `Event::DocType` declarations, entity expansion tricks, and nesting depths beyond `16`. That protects RSS/Atom feeds, sitemaps, and XML catalogs from billion-laughs expansion and deep-recursion stalls.

### How are `ruzstd` Tier-A data packs decoded safely?

The `10` bundled Tier-A data packs are decoded by pure-Rust `ruzstd` (`dict_builder` disabled) rather than custom C bindings. Combined with the `15 MiB` aggregate pack cap (`636,640 B` actual in `v0.5.0`), pack loading stays deterministic and memory-safe.

### How does `jaq-core` stay sandboxed when slicing structured data?

Because `jaq-core` does not expose a native instruction-fuel limit, Beast Search enforces an AST allowlist that bans `while`, `until`, `repeat`, and unbounded recursion. It also strips I/O functions and enforces strict input byte caps, output count/byte caps, and recursion depth limits.

### Does `bs mcp --http` require authentication by default?

Yes. Running `bs mcp --http` binds to loopback by default and requires Bearer authentication unless you explicitly opt out with `--no-auth`. It is designed to prevent accidental exposure of a local search server to untrusted LAN peers or cross-origin browser scripts.

### What HTTP hardening headers and limits protect `bs mcp --http`?

The HTTP MCP transport rejects unexpected `Origin` headers with `403`, enforces `Host` allowlists against DNS rebinding, caps incoming requests at `1 MiB`, applies rate limiting, and cuts off streaming response bodies at `2 MiB`. Oversized tool outputs spill cleanly to isolated temp files with truncation hints.

### Why is `bs_run` declared with `readOnlyHint: true` and `destructiveHint: false`?

All `53` canonical actions exposed by `bs_run` perform read-only search, extraction, analysis, or local-allowlisted inspection without mutating user repositories or system state. Declaring `readOnlyHint: true`, `destructiveHint: false`, and `idempotentHint: true` lets MCP hosts safely auto-approve read workflows without granting write privileges.

### Does Beast Search send telemetry, analytics, or usage pings home?

No remote telemetry leaves your machine by default. Beast Search is zero-key, local-first, and sends outbound HTTP requests strictly to the public APIs, feeds, or URLs required to fulfill the command you invoked (or optional pinned runtime asset fetches unless disabled).

### What are the local analytics spool and CSPRNG daily salts?

Local analytics events recorded on disk are hashed using CSPRNG-generated `daily_salts` so identifiers rotate cleanly and cannot be reversed from a public hardcoded key. The spool schema is unified with the `redb` store so drained records are processed consistently without silent drops.

### Why does `bs auth` exist if Beast Search is zero-key?

Core search, fetching, docs, papers, local search, jobs, OSINT, and YouTube work with zero keys and zero logins. `bs auth` is strictly an optional, fail-closed helper for users who choose to supply a dedicated burner-account credential for login-gated non-YouTube social reads.

### Which platforms does `bs auth` support?

`bs auth` accepts five optional read-only platform slugs: `x`, `instagram`, `linkedin`, `facebook`, and `tiktok`. Passing any other name returns `UNSUPPORTED_PLATFORM` with exit code `2`.

### What are the Terms of Service risks of using `bs auth`?

Unofficial read-only social authentication may violate platform Terms of Service, trigger rate limits, or lead to account suspension. Never store your primary personal or work account cookie; use only a disposable burner account if you decide to opt in, as documented in [`docs/auth.md`](../../docs/auth.md).

### Why does `bs auth set` require `--accept-tos`?

Requiring `--accept-tos` prevents accidental or automated storage of unofficial social credentials without an explicit human acknowledgment of the platform risk. Omitting the flag fails closed with `TOS_NOT_ACCEPTED` (exit code `2`).

### Why can't I pass my cookie or token directly as a CLI argument?

Raw CLI arguments leak into shell history files and OS process listings (`ps`, Task Manager) readable by other processes or logs. `bs auth set` accepts credentials strictly via `--stdin` or `--from-env <ENV_VAR>`, and rejects passing both or neither with `INVALID_ARGS`.

### What is the maximum credential size `bs auth set` accepts?

Credential payloads are capped at `64 KiB`, and empty or whitespace-only inputs are rejected. Exceeding the limit returns `CREDENTIAL_TOO_LARGE` (`exit_code: 2`), while blank input returns `EMPTY_CREDENTIAL`.

### How does Beast Search encrypt optional auth files when used?

Encrypted fallback storage (`auth.enc`) uses pure-Rust `chacha20poly1305` AEAD encryption with CSPRNG-generated keys and nonces. Tampering with ciphertext, nonces, or tags fails authentication immediately instead of returning silently corrupted secrets.

### What happens when no OS keyring backend is available?

`bs auth set` fails closed with `KEYRING_UNAVAILABLE` (exit code `2`) rather than silently dropping credentials onto disk in plaintext. On headless Linux containers or CI boxes without a working keyring service, no file is written unless you explicitly opt in.

### How do I intentionally opt into local file storage on a headless host?

Pass both `--accept-tos` and `--allow-plaintext-auth-file` alongside `--stdin` or `--from-env`. Beast Search restricts permissions to the current user (best-effort POSIX `0600` or Windows `icacls` SID ACL) and emits a loud plaintext storage warning on both `set` and `status`.

### How are secrets protected in memory and debug logs?

Credentials are wrapped in `SecretString` with `zeroize` on drop so memory is overwritten when values go out of scope. Rust `1.101` redacted `Debug` helpers render secrets as `[REDACTED]` and omit `serde::Serialize`, ensuring tokens never leak into `{:?}` logs or JSON dumps.

### What does `bs auth status` display for a configured platform?

`bs auth status` reports whether a platform is configured, the active `storage_mode`, and a truncated 16-character lowercase hex `account_hash` (domain-separated). It never prints, echoes, or reconstructs the underlying cookie or token.

### What does `bs auth verify` check?

`bs auth verify <platform>` reads the stored metadata and backend record to confirm the credential can be decrypted or retrieved and that its integrity and `account_hash` match. If verification fails, it exits with `AUTH_VERIFICATION_FAILED` (`exit_code: 1`).

### How does `bs auth remove` wipe stored credentials?

`bs auth remove <platform>` deletes the metadata entry, clears the OS keyring slot when active, and performs a best-effort zero-overwrite (up to `1 MiB`) before unlinking any local credential file. That reduces the chance of stale secrets lingering in your cache directory.

### Does `bs auth` expose a network API or MCP action?

No. `bs_run` is read-only and never accepts, stores, lists, or returns raw credentials from `bs auth`. Credential management stays strictly on the local CLI so an AI agent cannot ask the server to exfiltrate tokens.

### How does `bs` verify downloaded `static-embed` runtime assets?

Runtime assets are downloaded into `<models_dir>/<asset>/<sha256>/<filename>` and checked against their pinned SHA-256 digest before an atomic `current.json` pointer swap. Detached manifest signatures use pure-Rust `ed25519-dalek` (`fail-closed` when required signatures are missing or invalid).

### What happens if a `static-embed` manifest signature is malformed or untrusted?

The `FailClosedVerifier` rejects missing, truncated, malformed, or untrusted `ed25519-dalek` signatures before any file becomes active. Existing verified assets remain untouched, and the error surfaces in `last_error` when running `bs status --json`.

### Can I audit the exact URL and SHA-256 of the `static-embed` download?

Yes. [`SECURITY.md`](../../SECURITY.md) lists the exact public, unauthenticated URLs and byte sizes for `model.safetensors` (`30,236,760` bytes, SHA-256 `f65d0f325faadc1e121c319e2faa41170d3fa07d8c89abd48ca5358d9a223de2`) and `vocab.txt` (`219,690` bytes). Neither file requires a login or account token.

### How does `bs visas` protect users from spoofed visa portals?

`bs visas` and `bs academia visa` restrict portal records to verified official government domains and omit hardcoded stale fee schedules that go out of date silently. Users always follow links back to the authoritative embassy or immigration site.

### Are `bs safety` outputs considered medical, legal, or financial advice?

No. Every `SafetyReport` and Markdown rendering includes `SAFETY_DISCLAIMER` stating that records come directly from public government and open-data feeds (`openFDA`, `CPSC`, `NHTSA`, `CFPB`, `DailyMed`, `Open Food Facts`, and global regulators). Always confirm critical decisions with official agencies or licensed professionals.

### Does Beast Search include secret-scanning protections when auditing repos?

Yes. Local repository inspection and security rules detect common credential patterns (`ghp_`, `github_pat_`, cloud keys, bearer tokens) and redact sensitive values before emitting summaries. Combine `bs` with dedicated CI secret scanners for full organizational coverage.

### How does Beast Search avoid leaving temporary files or partial downloads behind?

Downloads stream to sibling temporary files guarded by a `.fetch.lock` file and only promote via atomic rename after size and SHA-256 checks pass. Interrupted transfers are cleaned up safely without corrupting the last known good artifact.

### What is the `cargo-audit` and `cargo-deny` status of `v0.5.0`?

The `v0.5.0` dependency graph passes `cargo-audit` with `0` known vulnerabilities and `cargo deny check` with exit code `0` under `AGPL-3.0-only` license policy. Pure-Rust crates (`ruzstd`, `ed25519-dalek`, `chacha20poly1305`, `jaq-core`, `quick-xml`, `serde-sarif`) keep the workspace free of new mandatory C FFI.

### Are there any pre-existing C FFI transitive dependencies documented in `deny.toml`?

Yes. `deny.toml` documents three pre-existing transitive `zstd-sys` chains (`wreq`/`wreq-util`, `tower-http -> async-compression -> compression-codecs`, and `tantivy-sstable`). Beast Search adds zero new mandatory C FFI roots in `v0.5.0`, and `openssl-sys` is absent from the dependency graph.

### Does Beast Search pass `cargo geiger` with zero unsafe blocks in workspace code?

All 14 workspace crates and `bs-cli/src/main.rs` enforce `#![forbid(unsafe_code)]`, yielding `0` `unsafe {` blocks in first-party code. That guarantee is checked automatically alongside `clippy -- -D warnings` on every release gate.

### How should I report a security vulnerability in Beast Search?

Do not open a public GitHub issue. Submit a private report through GitHub Security Advisories as described in [`SECURITY.md`](../../SECURITY.md), including the affected crate or flag, minimal reproduction steps, `bs --version`, and your OS.

## 6. local_runtime, Offline e Desempenho

### What is `local_runtime` in Beast Search `v0.5.0`?

`local_runtime` is the pure safe-Rust subsystem in `bs-core` that handles bounded on-device semantic indexing (`static-embed`), deterministic structured extraction fallback, verified asset caching, and read-only status reporting. It replaces the deprecated orphan `local_ai` design with explicit limits and honest readiness reporting.

### What is the honest `W05` split between `static-embed` and `compact-extract`?

During empirical `W05` evaluation, `static-embed` passed its usefulness and footprint targets and ships as the optional on-device semantic indexing asset (`~29 MiB` cached on disk, `~3.7 MiB` packed in memory). Neural `compact-extract` received an honest `NO-GO` verdict (`compact_extract_ready: false`), so structured extraction uses fast pure-Rust deterministic parsers with zero neural extraction download.

### Why is `compact_extract_ready` always `false` in `v0.5.0`?

The field remains in `schema/runtime_assets_status_v050.json` for schema compatibility, and reports `false` (`disabled_no_go_deterministic_fallback`) because no neural extraction weights are shipped or downloaded. Rather than shipping a weak or misleading stub, `bs` runs deterministic `JSON-LD`, hydration, table, DOM-density, and document parsers directly.

### How fast is the deterministic extraction fallback compared to loading a model?

Deterministic extraction finishes in under `1 ms` on typical pages with zero model download, zero warm-up latency, and zero GPU requirement. It extracts titles, up to `8` key facts, up to `8` numeric lines, and up to `16` deduplicated HTTP(S) URLs inside untrusted-data boundary framing.

### How large is the `static-embed` download on disk and in memory?

The pinned `model.safetensors` (`30,236,760` bytes / `28.84 MiB`) and `vocab.txt` (`219,690` bytes / `214.5 KiB`) occupy roughly `29 MiB` on disk in the OS cache directory. At runtime, Beast Search packs the semantic table into roughly `3.7 MiB` in memory (`EMBED_DIM = 256`, `130` bytes per entry with half-precision scale).

### Does `static-embed` make any cloud API calls during embedding or indexing?

No. Once fetched and SHA-256 verified locally (or when falling back offline), every embedding lookup and cosine similarity calculation executes completely on-device inside pure safe Rust. No document text or query tokens ever leave your machine for embedding generation.

### What happens when `static-embed` assets have not been downloaded yet?

Beast Search degrades gracefully to its built-in deterministic fallback embedding table (`DEFAULT_FALLBACK_VOCAB = 4096`). Search, extraction, and local indexing continue working offline without crashing or blocking on a network fetch.

### What hard execution caps protect `local_runtime` from runaway usage?

`local_runtime` enforces three compile-time constants: `MAX_CONTEXT_TOKENS = 2048`, `INFERENCE_TIMEOUT_MS = 5000` (`5 s` wall-clock deadline), and `MAX_CONCURRENT_INFERENCES = 2` via a process-wide semaphore. Exceeding those limits returns explicit typed `LocalRuntimeError` variants instead of hanging or exhausting memory.

### How do I resolve the cache directory where runtime assets live?

Precedence is strictly unified across all platforms: `$BS_CACHE_DIR/models`, then `$XDG_CACHE_HOME/beast-search/models`, then `%LOCALAPPDATA%\beast-search\models` on Windows, `~/Library/Caches/beast-search/models` on macOS, and `~/.cache/beast-search/models` on Linux. Running `bs status --json` prints the exact resolved `cache_dir` without creating any directories.

### Is `bs status --json` safe to run in read-only environments?

Yes. `bs status --json` performs a strictly read-only probe of the resolved cache directory and creates or modifies zero files. It returns all 7 fields conforming to `schema/runtime_assets_status_v050.json`: `ready`, `version`, `bytes`, `cache_dir`, `compact_extract_ready`, `static_embed_ready`, and `last_error`.

### What disables automatic `static-embed` asset fetching?

Fetching is skipped automatically whenever you pass `--no-fetch-runtime` or `--offline`, or set `BS_OFFLINE=1` or a truthy `CI` environment variable (such as `CI=1` or `CI=true`). On `--quiet`, `--json`, `CI`, or non-TTY stderr, fetch progress notices are also suppressed so structured stdout stays clean.

### How does `bs` behave in completely air-gapped or offline networks?

With `--offline` or `BS_OFFLINE=1`, Beast Search performs zero remote fetches for runtime assets or online search APIs. You can still run `bs status --json`, `bs local` full-text/regex/EXIF/trigram searches, `bs git` repository analysis, `bs extract` on local inputs, and query the `10` bundled Tier-A data packs (`636,640 B`).

### What are the `10` bundled Tier-A data packs and why are they so small?

Tier-A packs ship curated open-data catalogs (`CC0-1.0` or `Unlicense` strictly) compressed with pure-Rust `ruzstd` directly inside the repository and build pipeline. Across all `10` packs, their aggregate compressed size is `636,640 B`, just `4.05%` of the `15,728,640 B` (`15 MiB`) hard budget cap.

### Can two `bs` processes safely share the same runtime asset cache?

Yes. Asset downloads acquire a sibling `.fetch.lock` file before streaming into a temporary staging path, verify SHA-256 digests, and update `current.json` with retried atomic renames. Concurrent callers either wait briefly or read the last verified `current.json` snapshot without seeing half-written files.

### Does `static-embed` require a GPU, CUDA, ROCm, or NPU?

No. `static-embed` uses pure-Rust CPU arithmetic (`EMBED_DIM = 256`) with zero GPU drivers, CUDA toolkits, or dynamic native ML runtimes required. It runs identically on laptops, minimal containers, CI runners, and developer workstations.

### What is the difference between `DEFAULT_ASSET_MAX_BYTES` and `DEFAULT_MANIFEST_MAX_BYTES`?

`DEFAULT_ASSET_MAX_BYTES` caps individual downloaded runtime asset blobs at `64 MiB`, while `DEFAULT_MANIFEST_MAX_BYTES` caps the JSON manifest metadata at `256 KiB`. Both limits prevent a misconfigured or hostile endpoint from filling disk space.

### What is the recorded release binary size of `bs` `v0.5.0`?

In the pre-PGO `benchmarks/v0.5.0.json` snapshot, `target/release/bs.exe` measured `30.98 MiB` (`32,488,960` bytes), built with `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, and `trim-paths = "object"`. The final LLVM PGO `v0.5.0` release snapshot refreshes that number directly in [`BENCHMARKS.md`](../../BENCHMARKS.md).

### How fast is cold start for `bs --version` and `bs status --json`?

In the recorded pre-PGO Windows 11 snapshot (`n = 15`), `bs --version` had a `33.57 ms` median (`MAD 2.52 ms`, mean `38.46 ms`, p95 `57.19 ms`), and `bs status --json` had a `33.76 ms` median (`MAD 1.75 ms`, mean `34.59 ms`, p95 `40.17 ms`). Because `bs` is a single native Rust binary, there is no interpreter startup penalty.

### What is the MCP `bs_run` latency and RSS footprint?

Across `200` offline `bs_run` calls (`MCP 2025-11-25`) in the recorded snapshot, `bs_run` averaged `0.19 ms` `p50` and `0.27 ms` `p95` with `0` errors. Peak RSS grew only slightly from `10.86 MiB` after init and `11.05 MiB` after `tools/list` to `11.83 MiB` (`12,402,688` bytes peak).

### Does Beast Search leak memory during sustained MCP sessions?

In the recorded `1,000`-request RSS soak test, memory settled at `18.59 MiB` with `-1.14%` drift across the run, staying well inside the `< 5%` drift gate. Bounded caches, spill files for oversized responses, and strict concurrency caps prevent unbounded heap growth.

### How does Rust `1.101.0` `#[optimize(size)]` and `#[optimize(speed)]` help performance?

Hot parsing, URL normalization, BM25F/RRF/SimHash ranking, and local search loops are tagged with `#[optimize(speed)]` to prioritize throughput. Cold CLI help screens, static catalogs, and TUI formatting helpers use `#[optimize(size)]` so cold paths do not bloat instruction caches or binary size.

### What is the role of LLVM PGO and fat LTO in `v0.5.0` release builds?

Production releases combine `[profile.release]` (`lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, `trim-paths = "object"`) with profile-guided optimization (`-Cprofile-generate` → representative workloads → `llvm-profdata merge` → `-Cprofile-use`). PGO improves branch layout on hot extraction, ranking, and MCP dispatch paths without adding runtime dependencies.

### Why is there a separate `[profile.ci-release]` profile in `Cargo.toml`?

`[profile.ci-release]` inherits `[profile.release]` but switches to `lto = "thin"` and `codegen-units = 16`. That keeps PR and CI build times fast while reserving full fat-LTO single-codegen-unit builds for final release binaries.

### How does `bs local` stay fast across large codebases and note vaults?

`bs local` streams matches through `grep-searcher` and `grep-regex` with optional trigram posting acceleration and strict filter flags (`--ext`, `--min-size`, `--max-size`, `--mime`). Because `bs-local` stays free of heavy HTTP/BoringSSL dependencies, local search remains lightweight and responsive.

### How does `bs_run` keep idle MCP token cost low?

Exposing a single `bs_run` tool rather than dozens of separate MCP tool schemas keeps the host's initial prompt overhead tiny on every turn. Combined with `text_only: true`, `budget_tokens`, and compact spill summaries, agents can run multi-step research DAGs without blowing through context budgets.

### What happens when a response exceeds the configured output or token budget?

Rather than truncating blindly mid-structure or dumping megabytes into agent context, Beast Search packs ranked results to fit `budget_tokens` and writes oversized payloads to isolated spill files with a clear truncation hint and follow-up path.

### Does `bs` perform OCR or Vision inference on scanned PDFs?

No. `v0.5.0` does not ship OCR or Vision models. When `pdf_oxide` encounters a PDF page, `bs` detects scanned vs. text-bearing pages honestly so callers know when embedded text is available versus when a page contains only raster imagery.

### How does Beast Search avoid spawning a headless browser for every fetch?

Most modern documentation, blogs, papers, and APIs return usable HTML, JSON-LD, hydration blobs, or RSS directly over HTTP. By combining `wreq` TLS fingerprinting, `dom_smoothie`/CETD extraction, and the sandboxed QuickJS-NG challenge solver, `bs` avoids the multi-hundred-megabyte RAM and startup cost of Chromium processes for routine reads.

### When should I clear or relocate `BS_CACHE_DIR`?

Set `BS_CACHE_DIR` if you want CI runners, containers, or multi-user hosts to share a persistent cache volume across invocations. To reclaim disk space, stop running `bs` processes and remove the `models/` subdirectory; `bs` will fall back cleanly to offline mode or re-fetch verified assets on the next online run.

### Does `bs status --json` verify every byte of `static-embed` on every call?

No, `bs status --json` is designed to be fast (`~33.76 ms` median) and read-only, so it performs a depth-bounded (`STATUS_SCAN_MAX_DEPTH = 4`) directory metadata scan and checks `current.json` manifest readability. Full SHA-256 verification happens during download/promotion and before activating a new asset directory.

## 7. Comparações e Alternativas

<!-- sanitize:comparison-start -->

### How does Beast Search compare to Tavily for AI agent search?

Tavily is a hosted commercial search API that requires an API key, monthly quota management, and sending every query through a third-party SaaS endpoint. Beast Search runs locally as a single zero-key Rust binary covering web search, extraction, docs, papers, OSINT, local files, and 53 MCP actions with no per-query bill. Choose Tavily if you want a fully managed cloud endpoint with zero local binary footprint; choose `bs` when you want zero-key privacy, offline local search, and deterministic structured extraction.

### How does Beast Search compare to Exa for semantic web search?

Exa specializes in hosted neural embeddings and similarity search over a proprietary cloud web index, billed per API call. Beast Search pairs multi-engine public web search with local `static-embed` semantic indexing, BM25F/RRF ranking, and deep vertical domains (papers, patents, legal, jobs, safety) with no API key required. Pair Exa when you specifically need its proprietary hosted crawl index; use `bs` as your primary zero-key workhorse.

### How does Beast Search compare to Brave Search API?

Brave Search API offers an independent hosted search index with a free tier that still requires registering an account and managing an API key. Beast Search works out of the box with zero registration, zero key rotation, and adds extraction, crawling, RSS, git analysis, package lookups, and local search in one binary.

### How does Beast Search compare to Serper or SerpAPI?

Serper and SerpAPI proxy commercial search engine results as JSON behind paid credit plans. Beast Search requires no credits or API keys and combines search results with full page extraction, `JSON-LD` parsing, PDF text extraction, and 32-step `batch` DAG orchestration in a single `bs_run` MCP call.

### How does Beast Search compare to Perplexity API?

Perplexity API sells hosted LLM-synthesized answers generated in the cloud, incurring token fees and tying retrieval to a specific model provider. Beast Search deliberately returns raw, grounded, cited, untrusted-framed evidence so *your* own agent or LLM performs synthesis with zero double-billing and zero vendor lock-in.

### How does Beast Search compare to Firecrawl for web scraping and Markdown extraction?

Firecrawl is a hosted/self-hostable crawling platform that leans on cloud infrastructure or headless browser clusters and API keys for managed use. Beast Search is a single lightweight Rust binary (`~31 MiB`, `#![forbid(unsafe_code)]`) with built-in SSRF/DNS pinning, `dom_smoothie` pruning, `pdf_oxide` PDF extraction, and QuickJS-NG challenge handling, zero Docker stack or Chromium fleet required. For heavily JavaScript-rendered single-page apps that truly require full browser interaction, pair `bs` with a dedicated browser tool.

### How does Beast Search compare to Jina Reader?

Jina Reader converts URLs to Markdown through a hosted HTTP proxy endpoint (`r.jina.ai`), which means external servers see every URL you fetch and rate limits apply without a paid key. Beast Search extracts Markdown, tables, footnotes, hydration JSON, and PDFs directly from your host with SSRF pinning, local caching, and zero external proxy logging.

### How does Beast Search compare to Crawl4AI?

Crawl4AI is a Python framework built around Playwright/Chromium for heavy dynamic browser crawling and LLM-assisted extraction hooks. Beast Search targets instant CLI/MCP ergonomics with zero Python environment, zero Chromium install, `~34 ms` cold starts, and `~12 MiB` MCP peak RSS. Use Crawl4AI when you already maintain a Playwright pipeline for complex interactive DOM flows.

### How does Beast Search compare to Scrapy?

Scrapy is a mature Python spider framework designed for writing custom, long-running, project-specific web crawlers with Twisted pipelines. Beast Search is a ready-to-run agent tool and CLI where common search, crawl, sitemap, RSS, extract, and vertical research tasks work immediately with one command or MCP action.

### How does Beast Search compare to SearXNG?

SearXNG is a self-hosted Python metasearch engine with a web UI that typically runs inside Docker with optional Redis caching. Beast Search gives you zero-key multi-engine search straight from a single binary without managing Docker containers, YAML engine configs, or a local web service, plus it adds `bs extract`, `bs local`, `bs git`, `bs research`, and `bs_run` MCP.

### How does Beast Search compare to DuckDuckGo-only MCP servers?

Single-engine DuckDuckGo MCP wrappers break whenever rate limits hit and expose no extraction, PDF parsing, local search, or domain verticals. Beast Search aggregates multiple zero-key engines with RRF deduplication, circuit breakers, fallback routing, and 53 canonical actions inside a single read-only `bs_run` tool.

### How does Beast Search compare to Playwright MCP or Puppeteer MCP?

Playwright MCP and Puppeteer MCP launch full browser instances for clicking, form filling, screenshots, and stateful UI testing, consuming hundreds of megabytes of RAM per session. Beast Search is orders of magnitude lighter and faster for reading, searching, extracting, and researching content. Use browser MCPs only when you genuinely need interactive clicks, logins, or visual screenshots; pair them with `bs` for everything else.

### How does Beast Search compare to Context7 for library documentation?

Context7 focuses on serving hosted, pre-indexed library documentation snippets via an API/MCP server. Beast Search's `bs docs` fetches live official documentation, package registries, Markdown `llms.txt` specs, and repo metadata directly with zero mandatory API key, keeping documentation lookups local and up to date across ecosystems.

### How does Beast Search compare to ripgrep (`rg`) for local search?

`rg` is the gold standard for ultra-fast terminal regex search, and Beast Search actually builds its local text/regex search on the same `grep-searcher` and `grep-regex` Rust crates. `bs local` adds agent-friendly JSON output, metadata filters (`--ext`, `--min-size`, `--max-size`, `--mime`), EXIF/XMP/ICC `--props`, offline volume snapshots, and `allow_local_roots` fail-closed MCP gating.

### How does Beast Search compare to `fd` or `fselect`?

`fd` excels at fast interactive filename finding, and `fselect` brings SQL-like predicates to filesystem queries. `bs local` incorporates structured file-attribute filtering into the same unified CLI and `bs_run` MCP interface alongside content search, trigram lookup, and document extraction.

### How does Beast Search compare to `jq` for JSON slicing?

`jq` is a ubiquitous C command-line JSON processor. Beast Search embeds pure-Rust `jaq-core`/`jaq-std`/`jaq-json` directly inside `bs extract` with a strict AST allowlist sandbox so structured filtering works identically across platforms without shelling out to external binaries or risking unbounded loops.

### How does Beast Search compare to `curl` + `html2text`?

Piping `curl` into `html2text` lacks SSRF/DNS pinning, TLS fingerprint profiles, redirect re-validation, decompression caps, QuickJS-NG challenge handling, `JSON-LD`/hydration extraction, and prompt-injection framing. Beast Search wraps all of those defenses and parsers into one deterministic command.

### How does Beast Search compare to yt-dlp for YouTube?

`yt-dlp` is the unmatched power tool for downloading video/audio streams and supporting hundreds of media sites via Python and ffmpeg. Beast Search focuses strictly on lightweight, zero-key metadata, search, and caption/transcript retrieval suitable for fast agent research without downloading gigabytes of video files.

### How does Beast Search compare to gh CLI for GitHub research?

GitHub's `gh` CLI is indispensable for authenticated repository workflows like opening PRs, reviewing diffs, merging, and managing releases. Beast Search is strictly read-only (`bs git`, `bs dev`) and handles unauthenticated discovery, local git analytics (`--since`/`--author`/`--path`), repo wikis/diagrams, and cross-ecosystem package comparisons. Keep `gh` for mutations; use `bs` for read-only research.

### How does Beast Search compare to Trivy for security and SBOM checks?

Trivy is a comprehensive Go vulnerability, container image, IaC, and SBOM scanner built for full DevSecOps CI pipelines. Beast Search's `bs osint` and `bs pkg` borrow read-only CycloneDX/SPDX and advisory lookup patterns for quick developer/agent context without claiming to replace a dedicated container or IaC scanner like Trivy.

### How does Beast Search compare to detect-secrets or gitleaks?

Dedicated secret scanners like `detect-secrets` and `gitleaks` should remain your authoritative pre-commit and CI gates for blocking leaked credentials. Beast Search includes lightweight secret/IOC pattern checks for read-only auditing and redaction hygiene inside agent outputs.

### How does Beast Search compare to paid academic databases like Scopus or Web of Science?

Scopus and Web of Science require expensive institutional subscriptions. Beast Search's `bs papers` and `bs academia` query open scholarly APIs (`OpenAlex`, `Semantic Scholar`, `Crossref`, `arXiv`, and more) with zero API keys, delivering citations, DOIs, abstracts, and open-access links to any researcher or agent.

### How does Beast Search compare to paid patent databases?

Commercial patent platforms offer deep legal workflow analytics behind steep annual seats. Beast Search offers zero-key public patent search and retrieval for rapid prior-art discovery and technical literature triage, complementing formal patent counsel tools.

### How does Beast Search compare to commercial SEO suites like Ahrefs or Semrush?

Ahrefs and Semrush maintain massive proprietary backlink graphs and historical rank trackers at enterprise pricing. Beast Search's `bs audit` focuses on fast, local, technical on-page SEO/AEO/GEO, Schema.org, accessibility, and header checks directly against live pages without subscription fees.

### How does Beast Search compare to commercial B2B prospecting tools like Apollo or ZoomInfo?

Apollo and ZoomInfo sell subscription contact databases enriched with proprietary phone/email records. Beast Search's `bs prospects` and `bs startups` rely exclusively on public web signals, open registries, and official feeds with zero hidden data brokering.

### How does Beast Search compare to paid job-board aggregators?

Paid job APIs charge per seat or per thousand listings while often lagging behind company career pages. Beast Search's `bs jobs` reads public ATS endpoints and RSS feeds directly using curated slug catalogs, giving fresh listings with zero API cost.

### How does Beast Search compare to OpenAI's built-in web search tool?

OpenAI's built-in web search runs exclusively inside OpenAI's hosted API, incurs per-call tool fees, and exposes no local file search, git inspection, or vertical APIs. Beast Search works across 12+ IDE and agent hosts, keeps local search and extraction on-device, and works with any model provider you choose.

### How does Beast Search compare to Anthropic's native web fetch / search?

Anthropic's hosted search and fetch tools are tightly coupled to Claude API sessions and run on Anthropic servers. Beast Search plugs into Claude Code, Cursor, Codex, Gemini CLI, OpenCode, Windsurf, and more via standard MCP (`bs_run`) with unified 53-action coverage, SSRF pinning, and offline capabilities.

### How does Beast Search compare to Gemini grounding with Google Search?

Gemini grounding binds retrieval tightly to Google's cloud endpoint and billing tier. Beast Search gives you vendor-neutral, zero-key search, extraction, and research that produces reproducible JSON/Markdown artifacts across any IDE, CLI, or CI runner.

### How does Beast Search compare to Mistral or DeepSeek web plugins?

Provider-specific plugins lock your tool layer to one vendor ecosystem and rarely cover local filesystem search, `bs papers`, `bs jobs`, `bs safety`, or `batch` DAG execution. Beast Search acts as a portable research substrate across whichever local or cloud model you run today.

### How does Beast Search compare to Qwen, Cohere, or Voyage embedding APIs?

Cloud embedding APIs such as Cohere or Voyage charge per token and transmit private notes or code over the internet. Beast Search's optional `static-embed` asset runs completely on-device in `~3.7 MiB` of RAM with zero per-token cost and instant offline fallback.

### How does Beast Search compare to Ollama or llama.cpp?

Ollama and llama.cpp run full generative language models for chat and completion, requiring gigabytes of RAM or VRAM. Beast Search does not try to replace your generative LLM; it is the lightweight retrieval, extraction, and tool layer (`~31 MiB` binary, `~12 MiB` MCP RSS) that feeds clean, cited context *into* Ollama, llama.cpp, or any cloud model.

### How does Beast Search compare to multi-tool MCP suites that expose 50+ separate tools?

Exposing 50+ separate MCP tools injects thousands of schema tokens into every single conversation turn, inflating latency and confusing tool selection. Beast Search exposes exactly `1` MCP tool (`bs_run`) routing `53` canonical read-only actions, keeping idle prompt overhead minimal while preserving full OpenAI `strict: true` schema compatibility.

### How does Beast Search compare to Readability.js or Trafilatura?

Readability.js requires Node.js and Trafilatura requires Python, each focusing primarily on article HTML cleanup. Beast Search compiles `dom_smoothie`, CETD text-density pruning, table/footnote preservation, `JSON-LD` parsing, and `pdf_oxide` into one dependency-free native Rust binary.

### How does Beast Search compare to `pdfplumber` or `pypdf`?

Python PDF tools are great inside data-science notebooks but require a Python runtime and extra native wheels. Beast Search embeds pure-Rust `pdf_oxide` (`icc-qcms` default, zero C FFI `icc-lcms2`) directly into `bs extract`, returning Markdown and scanned-vs-text diagnostics in the same tool pipeline.

### How does Beast Search compare to `feedparser` (Python)?

`feedparser` is a classic Python library for RSS/Atom parsing. Beast Search uses pure-Rust `feed-rs` paired with hardened `quick-xml` (`DocType` and deep nesting rejected) so feed ingestion runs safely inside a single static binary.

### How does Beast Search compare to `whois` / `dig` / `nmap`?

`nmap` is an active network port scanner meant for authorized infrastructure testing. Beast Search is strictly passive and read-only (`bs osint` DNS/RDAP/CT/passive checks, zero active scanning or exploitation), making it safe for everyday research and domain verification.

### How does Beast Search compare to Yuka for food-label scoring?

Yuka is a mobile consumer app focused on barcode scanning. Beast Search's `bs safety --category food-score` exposes a transparent, scriptable, zero-key `0–100` score and full `FoodScoreBreakdown` from Open Food Facts directly inside your terminal or agent workflow.

### How does Beast Search compare to using a headless browser like Chrome or `obscura` directly?

Headless browsers excel at executing arbitrary modern SPAs, verifying responsive mobile/desktop layouts, and capturing visual screenshots. Beast Search excels at fast HTTP/API retrieval, vertical structured data, local search, and 32-step research DAGs. Best practice is to use `bs` for 90% of reading/research and escalate to a headless browser only when visual rendering or interactive DOM state is required.

### How does Beast Search compare to building a custom Python MCP wrapper?

Custom Python scripts require virtualenv management, break on missing wheels, lack `#![forbid(unsafe_code)]`, and rarely implement SSRF DNS pinning, `allow_local_roots` taint blocking, or QuickJS-NG sandboxing. Beast Search ships those security boundaries, 53 typed actions, and 4 SDKs out of the box.

### How does Beast Search compare to `lynx` or `w3m`?

`lynx` and `w3m` are interactive terminal browsers for manually reading pages. Beast Search is engineered for structured, machine-readable agent pipelines, offering JSON schemas, `budget_tokens` packing, `batch` DAG execution, and citation-ready Markdown.

### How does Beast Search compare to `wget` mirroring?

`wget` mirrors raw HTML trees without semantic pruning, duplicate detection, token budgets, or prompt-injection framing. Beast Search's `bs crawl` respects `robots.txt`, deduplicates near-identical pages, prunes boilerplate, and outputs clean, compact Markdown ready for LLM consumption.

### How does Beast Search compare to `git log` / `git grep`?

`git log` and `git grep` are indispensable native commands for exact Git operations. Beast Search's `bs git` adds structured contributor/churn summaries (`--since`/`--author`/`--path`), entity-level skeleton diffs, wiki/diagram helpers, and allowlist-gated MCP exposure inside `bs_run`.

### How does Beast Search compare to paid RSS/news aggregators like Feedly Pro?

Feedly Pro provides polished cloud reading apps and team feeds behind monthly subscriptions. Beast Search runs zero-key RSS/Atom monitoring, `bs watch` diff rules, and `bs news` curation locally via `feed-rs` and OPML packs with zero account required.

### When should I *not* use Beast Search alone?

Do not use Beast Search alone when a task requires authenticated writes (opening PRs, sending emails, editing cloud docs), interactive browser logins/CAPTCHAs, visual CSS layout verification, OCR on scanned image PDFs, or active penetration testing. Pair `bs` with specialized write tools, browser automation, or dedicated DevSecOps scanners for those jobs.

<!-- sanitize:comparison-end -->

## 8. 4 SDKs, CI e Testes

### Which 4 official SDKs ship with Beast Search `v0.5.0`?

Beast Search ships four SDKs wrapping the `bs` CLI contract consistently: **Rust** (`crates/bs-sdk`), **Go** (`sdk/go`), **Python** (`sdk/python`), and **TypeScript/Node** (`sdk/ts`). All four provide binary auto-resolution, typed command builders, structured error decoding, and offline-friendly test harnesses.

### How does binary resolution precedence work across the SDKs?

The Rust `bs-sdk` `resolve_binary` helper checks: (1) an explicit path passed to the client, (2) the `BS_BIN` environment variable, (3) directories on `PATH`, and (4) default OS cache directories. If no executable is found, it returns `BeastSdkError::BinaryNotFound` listing every location searched.

### How do the SDKs handle structured errors from `bs`?

All SDKs parse the frozen `ErrorEnvelope` schema (`1.0.0`) from exact JSON output or the final `{...}` line emitted by a subprocess. Callers receive structured `{ error, why, suggestion, example }` fields instead of brittle regex scraping over stderr prose.

### What lifecycle hooks does `bs-sdk` provide in Rust?

`bs-sdk` defines the `SdkHook` trait emitting `HookEvent` (`SCHEMA_VERSION = "1.0.0"`) across three stages: `before_call` (which can abort execution with `BeastSdkError::HookAborted`), `after_call` (with `elapsed_ms` and `exit_code`), and `on_error` (with the decoded `ErrorEnvelope`).

### How do I unit-test `bs-sdk` webhooks without making real network calls?

Attach `DryRunTransport` to `WebhookHook` in your unit tests. It still runs `bs_core::ssrf::validate_url` against every destination URL and records `RecordedWebhookPost` payloads in memory so CI stays completely offline and deterministic.

### Is `crates/bs-sdk` safe to embed in `#![forbid(unsafe_code)]` Rust services?

Yes. `bs-sdk` enforces `#![forbid(unsafe_code)]` at the crate root, builds cleanly under Edition 2024 and MSRV `1.101`, and adds zero heavy scraping or HTTP dependencies directly to your application crate.

### Which Rust toolchain and MSRV are required to build Beast Search `v0.5.0`?

The workspace requires **MSRV `1.101`** (`rustc 1.101.0`, Edition `2024`). Upgrading with `rustup update stable` unlocks `trim-paths = "object"`, `#[optimize(size/speed)]`, redacted `Debug::*_with`, `Vec::try_remove`, byte-slice `split_once`, and `Windows` `CommandExt::inherit_handles`.

### How many automated tests verify Beast Search `v0.5.0`?

The `v0.5.0` verification suite passes **`5,099` Rust tests** (`+ 53` doc-tests) plus **`71` Go/Python/TypeScript SDK tests**, totaling **`5,170`** automated checks with `0` failing and `0` `#[ignore]`d tests.

### How are the `71` non-Rust SDK tests distributed?

The Go, Python, and TypeScript SDK suites collectively run `71` contract, builder, error-envelope, and binary-resolution tests (spanning `sdk/go`, `sdk/python`, and `sdk/ts`). Every SDK test runs deterministically offline without live API keys.

### Why are `proptest` cases counted as one test function rather than 256?

Each `proptest!` block runs `256` randomized inputs in PR CI (and `1,000` in nightly), but Beast Search's anti-padding audit counts each `proptest!` function as **1** real test. That ensures the `5,099` Rust test count reflects genuine, distinct coverage rather than inflated iteration multipliers.

### What role do `insta` golden snapshots play in `bs-extract`?

`insta` snapshots lock exact Markdown output across all 5 fence scanners, table renderers, footnote extractors, and `extract --mode structured`. Any unintended drift in escaping, fence nesting, or structured fields fails deterministically in CI.

### How does Beast Search test HTTP error paths and fault injection offline?

Integration tests use `wiremock` (`0.6`) to spin up local loopback mock servers returning timeouts, 429 rate limits, malformed HTML, gzip bombs, redirect loops, and invalid XML. That tests resilience deterministically without hitting live third-party websites in CI.

### What does `assert_cmd` + `predicates` verify for the `bs` CLI?

CLI contract tests execute the compiled `bs` binary end to end and assert exit codes, stdout/stderr separation, `--json` schema validity, `--offline` silence, and structured `ErrorEnvelope` fields across platforms.

### How many `cargo-fuzz` targets live in the repository?

The `fuzz/` workspace contains **`7` fuzz targets** exercising untrusted parsers, URL normalization, extraction pipelines, archive/markup handlers, and structured input boundaries. Modified crates re-run their corresponding fuzz targets during security gates.

### Why does Beast Search run `cargo-nextest` in CI and local verification?

`cargo-nextest` executes each Rust test in an isolated process with parallel scheduling, catching accidental global-state coupling, speeding up the `5,099`-test suite, and producing clear failure summaries.

### How do I run the full Rust test suite locally?

Run `cargo nextest run --workspace --all-targets` (or `cargo test --workspace --no-fail-fast`) followed by `cargo test --workspace --doc` for the `53` doc-tests. Both require Rust `1.101.0`+ and work completely offline.

### How do I run the Go, Python, and TypeScript SDK test suites?

Run `go test ./...` inside `sdk/go`, `pytest` inside `sdk/python`, and `npm test` inside `sdk/ts`. Each suite validates typed argument generation, `ErrorEnvelope` parsing, and binary resolution against stub executables.

### What static analyzers run on every Beast Search CI gate?

CI enforces `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo audit` (`0` vulnerabilities), and `cargo deny check` (exit `0` for `AGPL-3.0-only` license and dependency-graph rules).

### How does automated sanitization checks protect public commits and documentation?

`the sanitization check` checks code, docs, SVGs, filenames, and manifests for stray secret tokens, unverified pack owners, unwanted tracked files, and unapproved external references outside comparison blocks.

### What does `the sanitization allowlist` control?

It keeps sanitization exemptions explicit, small, and easy to review: listing approved crate import tokens, verified manifest owners, required public API hostnames, security test fixtures, and comparison section boundaries. It never allows unverified manifest owners or raw secrets.

### How does `the strict pack license check` validate data packs?

It checks that `sources/pack_manifest.toml` has real pinned SHA-256 hashes (no all-zero stubs), verified source owners, `pin_verified = true` on every entry, Tier-A SPDX licenses strictly inside `{CC0-1.0, Unlicense, US-Gov-PD}`, and total Tier-A compressed size `<= 15,728,640` bytes (`15 MiB`).

### What does `the 500-entry FAQ validator` check?

It verifies valid UTF-8 with zero replacement chars or NUL bytes, the exact 10 locked `##` section headings and quotas (`35+55+60+130+55+30+45+35+35+20 = 500`), unique normalized question stems, substantial answers (`>= 2` sentences or `>= 120` chars outside code blocks), comparison markers on `## 7`, valid relative links, and zero stale metrics.

### What does `the internal link validator` validate?

It parses Markdown links across root docs, `docs/`, `i18n/`, and `FAQ.md` to confirm every relative file path resolves to an existing file on disk. That keeps documentation navigation healthy after refactors or crate merges.

### How does `the pre-release manifest check` guard releases?

It checks that version strings, MSRV `1.101`, MCP metadata (`server.json`), npm/PyPI manifests, and pre-release packaging templates stay synchronized without fabricating unreleased GitHub archive SHA-256 hashes.

### Why are `CI=1` runs guaranteed not to download `static-embed` weights?

Automated CI runners set `CI=1` (or `CI=true`), which Beast Search treats as an automatic signal to skip remote `static-embed` downloads and suppress stderr fetch notices. Tests stay fast, deterministic, and independent of external Hugging Face uptime.

### Can I run `bs-core` tests under `miri`?

Targeted `miri` checks can run on pure-Rust crates and modules that do not link `wreq`/BoringSSL or platform C TLS libraries. Because all 14 workspace crates enforce `#![forbid(unsafe_code)]`, `miri` serves as an extra check on any transitive pure-Rust data structures.

### Does `cargo deny` check both licenses and duplicate/banned crates?

Yes. `cargo deny check` validates `AGPL-3.0-only` license compatibility across the full dependency graph, flags known advisories, checks duplicate-version bloat, and enforces the `deny.toml` allowlist (confirming `openssl-sys` is absent and no new `zstd-sys` roots appear).

### What GitHub Actions speed up Rust builds in CI?

The CI workflow uses path filters (`dorny/paths-filter`) for docs-only fast paths, shared Cargo caching (`Swatinem/rust-cache`), and optional per-OS `sccache` caching, plus `[profile.ci-release]` (`lto = "thin"`, `codegen-units = 16`) for fast PR builds.

### How are the Python and TypeScript SDK packages configured for publishing?

`sdk/python/pyproject.toml` and `sdk/ts/package.json` declare `v0.5.0` metadata aligned with the Rust CLI and `server.json`. Both mirror the exact CLI flag names and `ErrorEnvelope` schema without bundling duplicate platform binaries.

### How do SDKs expose `bs_run` or MCP helpers versus direct CLI invocation?

The 4 SDKs invoke the local `bs` executable directly using typed argument builders for lowest latency and full CLI flag parity. For AI agent hosts that speak MCP, use `bs mcp` (stdio or HTTP) directly to expose `bs_run` (`53` canonical actions).

### What happens if an SDK passes invalid flags or an empty query?

The subprocess exits non-zero with a structured `ErrorEnvelope` JSON payload explaining the error code, why it occurred, a concrete suggestion, and a valid example command. The SDK surfaces that envelope directly so callers can recover cleanly.

### How are full verification checks run on Windows?

CI and local Windows check runs execute formatting (`cargo fmt --check`), Clippy (`-D warnings`), `cargo-nextest` across the workspace, and the documentation and manifest validators in sequence, recording actual measured test counts directly from the test runner.

### Do the SDKs enforce strict timeouts or cancellation?

Callers can pass process/context cancellation (Go `context.Context`, Python subprocess timeouts, Node `AbortSignal`, or custom `CommandRunner` implementations in Rust) so hung subprocesses never stall upstream services.

### How do I verify a local release binary matches `v0.5.0` and has no leaked host paths?

Run `./target/release/bs.exe --version` to confirm `bs 0.5.0`, inspect `./target/release/bs.exe status --json`, and verify that no absolute local home-directory path strings appear in the compiled binary (enforced by `trim-paths = "object"`).

### Where are empirical benchmark numbers and test counts recorded?

Structured benchmark snapshots live in [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) and human-readable summaries live in [`BENCHMARKS.md`](../../BENCHMARKS.md). CI verification gates regenerate test counts directly from real test runner output rather than manual estimates.

## 9. Solução de Problemas e Códigos de Erro

### Why do I get `LOCAL_ROOT_DENIED` when calling `bs_run` on a local folder?

By default, `allow_local_roots` is empty (`[]`) in the MCP server, so every local-path action (`local`, `git`, `skill_search`, `pkg.manifest`, `colors.from_image`, `design.lint`) fails closed. Add the exact directory you intend to expose to `allow_local_roots` in your `config.toml` and restart the MCP server.

### Why do I get `SENSITIVE_PATH_DENIED` even inside an allowlisted directory?

Beast Search unconditionally blocks `.git`, `.ssh`, `.env*`, credential files, symlink escapes pointing outside an allowlisted root, and NTFS alternate data streams (ADS). Move non-sensitive files out of protected dot-directories if you need `bs local` to inspect them.

### What causes `KEYRING_UNAVAILABLE` during `bs auth set`?

No active OS keyring backend was detected (common in headless Linux containers, SSH sessions without D-Bus/Secret Service, or locked keychains). Either unlock/configure your OS keyring or explicitly opt into restricted-permission local file storage by passing `--accept-tos --allow-plaintext-auth-file`.

### Why does `bs auth set` fail with `TOS_NOT_ACCEPTED`?

You omitted `--accept-tos`. Because optional non-YouTube social authentication is unofficial and carries platform ToS risks, `bs auth set` requires explicit acknowledgment via `--accept-tos` every time a credential is stored.

### How do I fix `UNSUPPORTED_PLATFORM` from `bs auth`?

`bs auth` only accepts the five slugs `x`, `instagram`, `linkedin`, `facebook`, and `tiktok`. YouTube works completely zero-key and does not need `bs auth`.

### Why did `bs auth set` return `EMPTY_CREDENTIAL` or `CREDENTIAL_TOO_LARGE`?

`EMPTY_CREDENTIAL` means the stdin stream or environment variable was blank or whitespace-only; `CREDENTIAL_TOO_LARGE` means the payload exceeded the `64 KiB` cap. Verify your pipe or env var holds only the required cookie/token value.

### What causes `INVALID_ARGS` on `bs auth set`?

You must supply **either** `--stdin` **or** `--from-env <ENV_VAR>`, never both and never neither. Also check that the named environment variable is actually exported in the current shell session before running `bs auth set`.

### What do `AUTH_NOT_CONFIGURED` and `AUTH_VERIFICATION_FAILED` mean?

`AUTH_NOT_CONFIGURED` (`exit_code: 1`) means no stored credential exists for that platform yet. `AUTH_VERIFICATION_FAILED` (`exit_code: 1`) means the metadata record, `account_hash`, or AEAD tag check failed; run `bs auth remove <platform>` and re-add the credential cleanly.

### Why does a URL fail with an SSRF or non-public IP error?

The target URL resolved to a loopback, private RFC1918, link-local, CGNAT, cloud metadata, unique-local IPv6, IPv4-mapped IPv6, NAT64, or 6to4 address, or redirected to one. Beast Search blocks all non-public IP classes by design to prevent SSRF.

### Why did a fetch stop with a redirect-limit error?

Redirect chains are capped at `MAX_REDIRECTS = 5`, and every hop is re-validated against the SSRF guard. If a link bounces through tracking/login loops, pass the canonical destination URL directly instead.

### Why did a remote download fail with a decompression or size-cap error?

HTTP gzip decompression is capped at `64 MiB`, `bs skill-search` zip extraction at `16 MiB`, `bs colors --from-image` inflate at `32 MiB`, `bs update` archives at `128 MiB`, and `.sha256` checksum files at `16 KiB`. Oversized or malformed payloads are aborted early to protect host memory.

### Why does `bs extract` reject a `jaq` filter expression?

The embedded `jaq-core` sandbox enforces an AST allowlist that bans `while`, `until`, `repeat`, unbounded recursion, and all I/O functions. Rewrite the expression using pure field selections, pipes, arrays, and bounded filters.

### Why did an RSS or XML feed fail to parse?

Streaming `quick-xml` rejects `Event::DocType` declarations, XML entity expansion, and element nesting deeper than `16`. If a feed serves an HTML error page or malformed DTD wrapper, check the URL directly with `bs fetch`.

### What does `bs status --json` showing `compact_extract_ready: false` mean?

That is **expected** in `v0.5.0`, not an error. Structured extraction runs fast pure-Rust deterministic parsers with zero neural extraction download; check `static_embed_ready` and `last_error` to assess `static-embed` status.

### Why is `static_embed_ready: false` right after installing `bs`?

If you installed offline, set `BS_OFFLINE=1`, ran under `CI=1`, or passed `--no-fetch-runtime`, `bs` intentionally skipped downloading `static-embed`. Even with `static_embed_ready: false`, search and local indexing continue working via the built-in fallback table.

### How do I troubleshoot a non-null `last_error` in `bs status --json`?

Inspect the message in `last_error`, it usually indicates a corrupted `current.json` manifest, a failed `ed25519-dalek` signature verification, or a SHA-256 mismatch from an interrupted download. Remove the affected `<models_dir>/static-embed/` directory and re-run online to fetch a clean verified copy.

### Why did `bs mcp --http` return `403 Forbidden` or `401 Unauthorized`?

`bs mcp --http` requires Bearer authentication by default (`401` if missing/invalid) and rejects unexpected browser `Origin` headers (`403`). Verify your client sends the configured `Authorization: Bearer <token>` header and matches the allowed `Host` loopback address.

### Why does a `bs_run` `batch` step fail with a taint error?

Per-tool taint blocking prevents untrusted outputs fetched earlier in a DAG from flowing into local-path arguments (`local`, `git`, `manifest`, `from_image`, `verify_pin`, `lint`, `target`, `subpath`). Split local file inspection into a separate, explicit user-initiated step rather than piping web output into local paths.

### Why is a `bs_run` response truncated with a spill-file path?

When a response exceeds the output ceiling or configured `budget_tokens`, `bs` writes the full output to an isolated spill file and returns a compact summary with the file path. Pass `text_only: true`, lower `limit`, or slice only the fields you need on the next call.

### Why does a `bs` command return `INVALID_ARGS` with exit code `2`?

Clap or the command validator rejected an unknown subcommand, missing required argument, or invalid flag combination. Read the structured `hint`/`suggestion` and `example` fields in the JSON `ErrorEnvelope` for the exact corrected syntax.

### Why did `bs local` return zero results on an existing codebase?

Check whether your query filter (`--ext`, `--min-size`, `--max-size`, `--mime`) excluded the target files, or whether the files sit inside ignored dot-directories like `.git`. Re-run with broader filters or inspect a specific path directly.

### Why does `bs safety` return an empty report with a warning for my country code?

An unrecognized `--country` value returns an empty `SafetyReport` containing `SAFETY_DISCLAIMER` and an actionable warning listing supported codes (`US`, `CA`, `GB`, `EU`, `IN`, `SG`, `JP`, `HK`, `AU`, `ZA`, `GLOBAL`). Aliases like `UK`, `England`, and `United States` normalize automatically.

### What should I do when one regional feed times out inside `bs safety`?

`bs safety` uses partial-failure resilience: a timed-out or non-XML regional feed records an entry in `warnings[]` without blocking healthy feeds. Re-run with a narrower `--country` filter or inspect `warnings[]` to see which upstream agency returned an HTTP error.

### Why does `bs search` return fewer results than `--limit`?

Some zero-key engines rate-limit bursts or return fewer unique hits after RRF deduplication across engines. Retry after a short pause, broaden your phrasing, or add a specific domain/vertical command (`bs docs`, `bs papers`, `bs git`).

### Why does `bs fetch` fail on a heavily JavaScript-rendered single-page app?

While `bs` handles lightweight challenges in its sandboxed QuickJS-NG runtime (`16 MiB` heap, `256 KiB` stack, `5 s` timeout), full client-side SPAs that require Chromium DOM execution or authenticated browser sessions fall outside HTTP extraction. Escalate those specific URLs to a headless browser tool.

### Why does `bs` report a PDF as scanned with minimal extracted text?

`pdf_oxide` extracts embedded text streams and detects image-only scanned PDFs honestly without running OCR. In `v0.5.0`, Beast Search does not bundle OCR or Vision models, so scanned image-only PDFs require an external OCR pass first.

### Why does `cargo build` fail saying edition `2024` or `rust-version 1.101` is unsupported?

Your local Rust toolchain is older than `1.101.0`. Run `rustup update stable` and confirm `rustc --version` prints `1.101.0` or newer before compiling from source.

### Why did `bs update` refuse to install an update archive?

`bs update` aborts if the `.sha256` file exceeds `16 KiB`, the archive exceeds `128 MiB`, or the computed SHA-256 digest does not match the checksum. Never bypass checksum verification; retry against the official GitHub release asset.

### Why do I see no stderr progress messages during `bs` execution?

Progress notices are intentionally suppressed when `--quiet`, `--json`, `CI=1`, or a non-TTY stderr pipe is detected so JSON stdout and CI logs remain clean and machine-parseable.

### Why does `bs` reject a webhook URL configured in `config.toml`?

`WebhookHook` validates URLs through `bs_core::ssrf::validate_url`. Localhost test servers (`127.0.0.1`), private LAN IPs, and non-HTTP(S) schemes are blocked; use a public HTTPS endpoint in production or `DryRunTransport` in unit tests.

### What exit codes does the `bs` CLI use?

`0` indicates success, `1` indicates runtime/operational failures (such as `AUTH_NOT_CONFIGURED`, `AUTH_VERIFICATION_FAILED`, or network errors), and `2` indicates usage, policy, or fail-closed validation failures (`INVALID_ARGS`, `KEYRING_UNAVAILABLE`, `TOS_NOT_ACCEPTED`, `CREDENTIAL_TOO_LARGE`).

### Why does `bs` fail to open its local database when another `bs` process is writing?

Embedded `redb` databases use exclusive write locks across processes. Wait for the concurrent command to finish, or use read-only queries (`bs status --json`) which do not contend on write locks.

### Why does Windows report a permission error when saving plaintext auth files?

When `--allow-plaintext-auth-file` is used on Windows, `bs` applies a current-user SID ACL via `icacls`. Ensure the resolved cache directory under `%LOCALAPPDATA%\beast-search` is owned by your user account and not blocked by controlled-folder access.

### How do I debug `bs` failing inside an MCP host like Cursor or another IDE host?

First verify the exact binary path and `--version` printed directly in your terminal, then run `bs status --json` and test `bs mcp` over stdio manually. Common host issues stem from stale `PATH` entries, missing `allow_local_roots`, or an older `bs` binary shadowed earlier on `PATH`.

### How do I capture clean diagnostics for a bug report?

Run `bs --version`, `bs status --json`, and reproduce the failing command with `--json` (redacting any private paths or URLs) plus your OS name and version. Never paste cookies, tokens, or `bs auth` secrets into a public GitHub issue.

## 10. Licenciamento, Governança e Comunidade

### What license is Beast Search (`bs`) distributed under?

Beast Search is published under the **GNU Affero General Public License v3.0 only (`AGPL-3.0-only`)**, as stated in [`LICENSE`](../../LICENSE) and `Cargo.toml`. If you modify Beast Search and offer it as a network service, `AGPL-3.0-only` requires making your corresponding source code available under the same license.

### Is a commercial dual license available for organizations that cannot adopt `AGPL-3.0-only`?

Yes. As documented in [`CLA.md`](../../CLA.md), the maintainer(s) may offer Beast Search under an alternative commercial dual license for organizations whose compliance policies prevent adopting `AGPL-3.0-only`. Reach out via the GitHub repository to inquire.

### What version is `CLA.md` and what does it grant?

[`CLA.md`](../../CLA.md) keeps its established **`v0.2.0`** commercial dual-licensing text (referring to `AGPL-3.0-only`). By submitting a contribution, you grant perpetual, worldwide, royalty-free copyright and patent licenses so the project can continue distributing under `AGPL-3.0-only` and optional commercial dual licensing.

### Do I have to sign `CLA.md` separately before opening a small PR?

No separate paper form is required, submitting a pull request, patch, or documentation change indicates agreement to the terms in [`CLA.md`](../../CLA.md). If you contribute on behalf of an employer, confirm you have authorization to agree to those terms first.

### What SPDX licenses are allowed for bundled Tier-A data packs?

Tier-A packs bundled inside Beast Search must strictly use public-domain-equivalent SPDX licenses from `{CC0-1.0, Unlicense, US-Gov-PD}`. Any catalog without an explicit compatible dedication (such as `NOASSERTION` or `All Rights Reserved`) is demoted to runtime-only Tier-B or dropped.

### How many Tier-A data packs are bundled in `v0.5.0` and what is their total size?

`v0.5.0` bundles **`10` verified Tier-A data packs** compressed with pure-Rust `ruzstd`, totaling **`636,640` bytes** against the hard `15,728,640`-byte (`15 MiB`) cap (`4.05%` of budget). Every pin carries a real verified commit SHA and `pin_verified = true` in `sources/pack_manifest.toml`.

### What is the `96`-entry clone ledger referenced in governance docs?

During `v0.5.0` engineering, **96** external reference repositories were audited under a 14-column clean-room clone ledger recording pinned 40-hex commit SHAs, SPDX licenses, inspection notes, and clean-room summaries. No incompatible license code was copied verbatim, and temporary clones were deleted after phase gates passed.

### Why are `spdx-license-list` and similar catalogs placed in Tier-B instead of Tier-A?

When a repository lacks a root `LICENSE` file or explicit `CC0-1.0` dedication (for example, `spdx/license-list-data` returned `NOASSERTION` with an "All Rights Reserved" web footer), Beast Search refuses to bundle it as Tier-A. Keeping it out of Tier-A protects downstream redistributors from ambiguous licensing.

### How is Beast Search governed?

Beast Search is a **maintainer-led** open-source project governed by [`GOVERNANCE.md`](../../GOVERNANCE.md) and [`MAINTAINERS.md`](../../MAINTAINERS.md). The Lead Maintainer holds final responsibility for release sign-off, security posture, architectural invariants, and community moderation.

### How are architectural or breaking changes decided?

Day-to-day bug fixes, tests, and docs land via standard pull requests once review and CI pass. Breaking changes to CLI flags, `bs_run` MCP schemas, crate boundaries, overlay/pack sets, or security defaults require discussion in a GitHub Issue or PR first and must be documented in [`UPGRADING.md`](../../UPGRADING.md).

### What core technical invariants must every accepted PR preserve?

Accepted PRs preserve `#![forbid(unsafe_code)]` across all 14 workspace crates and `bs-cli/src/main.rs` (`MSRV 1.101`, Edition `2024`, `trim-paths = "object"`), fail-closed security defaults (`allow_local_roots = []`, fail-closed `bs auth`), the 1-tool `bs_run` MCP surface (`53` actions), and empirical verification (`5,099` Rust + `53` doc + `71` Go/Py/TS = `5,170` tests).

### Where should I report bugs, feature requests, or documentation typos?

Open a GitHub Issue at [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search) with `bs --version`, OS details, exact reproduction steps, and expected versus actual output. Remember never to post security vulnerabilities or private credentials in public issues.

### How are security disclosures handled?

Security reports go strictly through private GitHub Security Advisories as outlined in [`SECURITY.md`](../../SECURITY.md). You can expect an initial acknowledgment within **72 hours** followed by coordinated assessment and disclosure once a fix is verified.

### Does Beast Search have a Code of Conduct?

Yes. All community spaces, issues, and pull requests follow [`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md) to keep discussions constructive, welcoming, and technically focused.

### Does Beast Search document accessibility standards?

Yes. [`ACCESSIBILITY.md`](../../ACCESSIBILITY.md) tracks CLI readability, screen-reader-friendly output options, plain-text/JSON alternatives, SVG `aria-label` attributes, and TUI ergonomics.

### How many languages does Beast Search's documentation cover?

Beast Search maintains translated documentation and localized FAQs across **19 languages** under `i18n/` (`ar`, `bn`, `de`, `es`, `fr`, `hi`, `id`, `it`, `ja`, `ko`, `pl`, `pt-BR`, `ru`, `sw`, `ta`, `tr`, `ur`, `vi`, and `zh-CN`), verified for UTF-8 cleanliness, link validity, and exact FAQ counts.

### What is the best way for a new contributor to get started?

Read [`CONTRIBUTING.md`](../../CONTRIBUTING.md), [`GOVERNANCE.md`](../../GOVERNANCE.md), and [`AGENTS.md`](../../AGENTS.md), verify your local toolchain runs Rust `1.101.0`, and run `cargo test --workspace --no-fail-fast` to confirm a clean baseline. Small improvements to tests, docs, SDK ergonomics, or parser edge cases are great first pull requests.

### Are third-party contributors credited in releases?

Yes. Accepted contributions are recognized in Git history and release notes inside [`CHANGELOG.md`](../../CHANGELOG.md), and contributors who help refine documentation, benchmarks, or security reports strengthen the entire project.

### Does Beast Search require any proprietary accounts or paid services to contribute?

No. Because Beast Search is zero-key, pure safe Rust, and backed by `5,170` offline deterministic tests, you can build, test, fuzz-check, and verify pull requests locally without buying any API keys or cloud credits.

### How can I stay updated on new `bs` releases and benchmarks?

Watch releases on GitHub, check [`CHANGELOG.md`](../../CHANGELOG.md) for release notes, review [`BENCHMARKS.md`](../../BENCHMARKS.md) for reproducible performance snapshots, and run `bs update` whenever you want to upgrade your local binary safely with SHA-256 verification.
