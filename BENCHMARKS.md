# Beast Search (`bs`) Benchmarks: `v0.5.0`

Empirical release benchmarks and verification posture for **Beast Search (`bs`)** (`AGPL-3.0-only`, Rust `1.101.0`, MSRV `1.101`). Structured snapshot data is recorded in [`benchmarks/v0.5.0.json`](benchmarks/v0.5.0.json).

> [!NOTE]
> **LLVM PGO + Fresh-IP Live `v0.5.0` Snapshot Recorded:** Offline CLI, MCP `bs_run`, binary size, and RSS soak numbers below come directly from the final LLVM PGO `bs 0.5.0` build recorded in [`benchmarks/v0.5.0.json`](benchmarks/v0.5.0.json) (`2026-12-29T21:34:02Z`). Fresh-IP live network suites (`30/30` search post-oracle-sync, `43/61` bots at `70.49%`, Peak RSS `37.27 MiB`) are also recorded in `benchmarks/v0.5.0.json`.

**Build profile:** Fat LTO stripped release build (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, `trim-paths = "object"`).

---

## Current `v0.5.0` Verification Snapshot

| Gate / Artifact | Result | Notes |
| :--- | :--- | :--- |
| **Workspace crates** | **`14` pure-safe-Rust crates** | `#![forbid(unsafe_code)]`, Edition `2024`, MSRV `1.101` (`bs-news` merged into `bs-social::news`) |
| **Automated test suite** | **`6,414` Rust tests (`+ 53` doc-tests) + `75` Go/Py/TS = `6,489` total** | `0` failing, `0` ignored |
| **Dependency security (`cargo audit`)** | **`0` vulnerabilities** | Pure-Rust `ruzstd`, `ed25519-dalek`, `chacha20poly1305`, `jaq-core`, `quick-xml`, `serde-sarif` |
| **License & graph policy (`cargo deny`)** | **Exit `0`** | `AGPL-3.0-only` compatible; zero new mandatory C FFI |
| **Tier-A `ruzstd` data packs** | **`10` packs · `636,640 B`** | Compressed against `15,728,640 B` (`15 MiB`) cap (`4.05%`) |
| **Clean-room clone ledger** | **`96` verified 14-column entries** | Pinned commit SHAs + SPDX license verification |
| **MCP interface** | **`1` tool (`bs_run`, `readOnlyHint: true`)** | `53` canonical read-only actions (`52` leaf `batch` actions, `markets` #53) |
| **Agent skills** | **`1` unified skill + `7` lazy references** | `skills/beast-search/SKILL.md` |

---

## Recorded PGO Snapshot (`benchmarks/v0.5.0.json`)

Recorded at `2026-12-29T21:34:02Z` on Windows 11 (`10.0.26300`, 16 CPUs, Python `3.15.3`, MCP protocol `2025-11-25`) against baseline `bs 0.4.10` (`31,514,112` B / `30.05 MiB`).

| Metric | Recorded PGO Result | Notes |
| :--- | :--- | :--- |
| **Release Binary Size** | `44.74 MiB` (`46,909,440` B) | `+14.68 MiB` (`+48.85%`) vs `bs 0.4.10` (`30.05 MiB` / `31,514,112` B) |
| **Cold Start (`bs --version`, n=15)** | `53.74 ms` median (`MAD 3.83 ms`) | Mean `59.34 ms`, p95 `76.22 ms` (`+0.78 ms` / `+1.47%` vs `bs 0.4.10` `52.96 ms`) |
| **`bs status --json` (n=15)** | `55.86 ms` median (`MAD 4.46 ms`) | Mean `61.85 ms`, p95 `83.33 ms` |
| **`bs hook session-start` (n=15)** | `57.63 ms` median (`MAD 3.06 ms`) | Mean `59.04 ms`, p95 `69.19 ms` (`--ide auto`, `CI=1`) |
| **MCP `bs_run` Latency (200 calls)** | `0.18 ms` `p50` / `0.31 ms` `p95` | `1` tool (`readOnlyHint: true`, `4,745` B min schema, `53` actions), `0` errors |
| **MCP `bs_run` RSS (200 calls)** | `11.71 MiB` (`12,279,808` B peak) | After init `10.92 MiB` → `tools/list` `11.13 MiB` → 200 calls `11.71 MiB` |
| **1,000-Request RSS Soak** | `11.73 MiB` final (`0.10%` drift) | Warmup `11.71 MiB` → final `11.73 MiB` (`0` errors); extended 1,050-req soak `11.79 MiB` peak (`0.37%` drift) |

### Live Network Suites (Fresh-IP Refresh & Oracle Sync)

Command: `bs.exe bench --search --bots --concurrency 4 --delay-ms 1500 --json` (`exit 0`, wall `105.18 s`, Peak RSS **`37.27 MiB`** / `39,084,032` B):

| Suite | Result | Latency (`med` / `p95`) | Notes |
| :--- | :--- | :--- | :--- |
| **Search (post-oracle-sync)** | **`30/30` (`100.0%`)** | `0.70 s` / `1.17 s` | Pre-sync was `29/30` (`96.67%`): `nginx documentation` returned official `docs.nginx.com` at #1 and #3 (`duckduckgo`). `crates/bs-cli/src/bench.rs` was synced with `live_search_30.rs` (`nginx.com`, `docs.openssl.org`, `openssl-library.org`, `html.spec.whatwg.org`, `datatracker.ietf.org`, `httpwg.org`). |
| **Bot-protection suite** | **`43/61` (`70.49%`)** | **`1.33 s` / `3.84 s`** | **`100%` passing:** `Akamai` (`8/8`), `PerimeterX` (`6/6`), `Anubis` (`3/3`), `AWS WAF` (`3/3`). |

Remaining `18/61` failures (`0` timeouts, `0` TLS errors): `Cloudflare` `9/16` (`7× HTTP 403`), `DataDome` `5/11` (`5× HTTP 403`, `1× HTTP 401`), `Imperva` `0/2` (`1× HTTP 403`, `1× HTTP 200 empty-or-tiny`), `Kasada` `2/3` (`1× HTTP 429`), `Fastly` `0/1` (`1× HTTP 200 empty-or-tiny`), `In-house` `7/8` (`1× HTTP 200 empty-or-tiny`). Status totals: `13× HTTP 403`, `3× HTTP 200 empty-or-tiny`, `1× HTTP 401`, `1× HTTP 429`. Beast Search detects and reports challenges honestly without bypassing CAPTCHAs or anti-bot gates.

### Tooling Note (`fast-anything`)

- `fast-anything` v4.0.1 session `my97b33s-214e42a5bd` (`scan_whole_status`, `342` files, `gain: 0.03`) returned empty `opportunities` and `attempts`; the `0.03` gain value was a heuristic placeholder rather than a measured speedup.

---

## On-Device Intelligence (`local_runtime` Scope)

- **`static-embed` (on-device semantic indexing: shipped):** custom-packed local runtime (`~29 MiB` cached on disk, `~3.7 MiB` packed in memory, integrity-verified SHA-256, zero cloud calls, graceful offline fallback). Cold-load, encode latency, and RSS delta benchmarks are not yet captured in `benchmarks/v0.5.0.json`.
- **`compact-extract` (deterministic fallback):** `compact_extract_ready: false` (`disabled_no_go_deterministic_fallback`). Structured extraction uses fast pure-Rust deterministic parsers (`JSON-LD`, hydration blobs, HTML tables, DOM density, PDF/markup extractors) with zero neural extraction download.

---

## Security & Sandbox Verification

- **`unsafe` Rust audit:** `0` `unsafe {` blocks (`#![forbid(unsafe_code)]` on all 14 `lib.rs` + `bs-cli/src/main.rs`).
- **SSRF & DNS-rebinding guard:** Rejects non-public IP classes, non-HTTP(S) schemes, mixed DNS answers, and unverified redirect hops (`MAX_REDIRECTS = 5`).
- **Fail-closed defaults:** `allow_local_roots = []` across every local-path MCP action with per-tool `batch` taint blocking; fail-closed `bs auth` OS keyring (`KEYRING_UNAVAILABLE` unless explicit `--accept-tos --allow-plaintext-auth-file`).
- **QuickJS-NG challenge sandbox:** `16 MiB` heap cap, `256 KiB` stack, `5 s` interrupt, zero filesystem/network/process/env access.

---

## Reproducible Commands

```powershell
# Build stripped Fat-LTO release binary (trim-paths = "object")
cargo build --release --bin bs

# Measure binary version and structured status
./target/release/bs.exe --version
./target/release/bs.exe status --json

# Run live search benchmark (30 authoritative-domain queries)
./target/release/bs.exe bench --search --json

# Run live bot-protection benchmark
./target/release/bs.exe bench --bots --json

# Run workspace verification gates
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --no-fail-fast
cargo audit
cargo deny check
```

---

License: `AGPL-3.0-only` · Source: [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search)
