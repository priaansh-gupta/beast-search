# Beast Search (`bs`) Benchmarks — `v0.4.0`

Empirical release benchmarks and verification results for **Beast Search (`bs`) `v0.4.0`** (`AGPL-3.0-only`). All live network tests ran unmocked against public endpoints with no API keys (`--delay-ms 1500 --cooldown-aware true --concurrency 2`).

**Test environment:** Windows 11 · Fat LTO stripped release build (`opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`).

---

## Summary Scorecard (`v0.4.0`)

| Benchmark / Gate | Scope | Measured Result | Footprint / Peak RSS |
| :--- | :--- | :--- | :--- |
| **Workspace Gates** | 15 crates (`fmt`, `clippy -D warnings`, `cargo test --workspace`) | **918 passed, 0 failed, 0 ignored** | `0` `unsafe` blocks · `0` warnings |
| **Release Binary & Startup** | Stripped Fat-LTO `bs.exe` (`bs --version`, 3 warm runs) | **93.57 ms** median (`86.45`–`130.43 ms`) | **27.774 MiB** (`29,123,072` B) |
| **Live Search (`bs bench --search`)** | 30 authoritative-domain queries (top-5 RRF) | **30 / 30 (100.0%)** · **0.6729 s** med · **0.9598 s** p95 | **20.28 MiB** (`21,262,336` B) |
| **Bot-Protected Fetch (`bs bench --bots`)** | 61 sites across 10 defense categories | **43 / 61 (70.49%)** · **1.1136 s** med · **3.2257 s** p95 | **36.47 MiB** (`38,244,352` B) |
| **HTML Parse (`bs_5000`)** | 5,000 nested `.item` nodes (100 release runs) | **1.1084 ms** avg (`0.7468 ms` parse, `0.2188 ms` CSS) | `34.0×` faster than `37.70 ms` Python BS4 + html5lib |
| **600-Page Crawl (`bs-crawl`)** | Bounded frontier + `redb` spill + streaming export | **100% bounded completion** | `< 100 MiB` cap (`33.41 MiB` baseline) |
| **4-Way Concurrent MCP** | Simultaneous `search` + 3 live `fetch`es over HTTP (`v0.3.0` baseline) | **4 / 4 HTTP 200** | **18.54 MiB** (`19,443,712` B) |

---

## 1. Release Binary & Startup

| Metric | Value | Notes |
| :--- | :--- | :--- |
| Binary path | `target/release/bs.exe` | Single self-contained native binary |
| Binary size | **29,123,072 B (`27.774 MiB`)** | Stripped Fat-LTO build (`bs 0.4.0`) |
| Warm startup (`bs --version`) | **93.57 ms** median | 3 warm runs: `86.45`–`130.43 ms` |
| Workspace crates | **15** pure-Rust crates | `edition = "2024"`, MSRV `1.98` |

---

## 2. Live Search (`bs bench --search`)

30 authoritative-domain queries executed live via `bs bench --search --delay-ms 1500 --cooldown-aware true --concurrency 2 --json`. A query passes when its expected authoritative domain appears in the top 5 RRF-fused (`k = 60`) results.

| Metric | Result |
| :--- | :--- |
| **Passed** | **30 / 30 (100.0%)** |
| **Median latency** | **0.6729 s** (`0.6729336 s`) |
| **p95 latency** | **0.9598 s** (`0.9598101 s`) |
| **Peak RSS** | **20.28 MiB** (`21,262,336` B) |
| **Minimum engines seen** | `1` |
| **Failures** | `0` |

> Live search pass rates naturally fluctuate with upstream search-engine rate limits and temporary cooldowns on shared residential or CI IPs.

| # | Query | Expected Domain (Top 5) | # | Query | Expected Domain (Top 5) |
| :-: | :--- | :--- | :-: | :--- | :--- |
| 1 | `rust programming language` | `rust-lang.org` | 16 | `nodejs documentation` | `nodejs.org` |
| 2 | `python documentation` | `python.org` | 17 | `typescript handbook` | `typescriptlang.org` |
| 3 | `tokio async rust` | `tokio.rs` | 18 | `go programming language` | `go.dev` |
| 4 | `mozilla developer network fetch` | `developer.mozilla.org` | 19 | `crates io rust packages` | `crates.io` |
| 5 | `wikipedia alan turing` | `wikipedia.org` | 20 | `github rest api` | `docs.github.com` |
| 6 | `rfc 9110 http semantics` | `rfc-editor.org` | 21 | `cloudflare workers docs` | `developers.cloudflare.com` |
| 7 | `git version control documentation` | `git-scm.com` | 22 | `webassembly specification` | `webassembly.org` |
| 8 | `sqlite documentation` | `sqlite.org` | 23 | `w3c html specification` | `w3.org` |
| 9 | `postgresql documentation` | `postgresql.org` | 24 | `unicode standard` | `unicode.org` |
| 10 | `docker engine documentation` | `docs.docker.com` | 25 | `ietf json rfc 8259` | `ietf.org` |
| 11 | `kubernetes concepts` | `kubernetes.io` | 26 | `arch linux wiki` | `archlinux.org` |
| 12 | `linux kernel archives` | `kernel.org` | 27 | `debian linux` | `debian.org` |
| 13 | `llvm compiler infrastructure` | `llvm.org` | 28 | `apache http server` | `apache.org` |
| 14 | `openssl documentation` | `openssl.org` | 29 | `gnu compiler collection` | `gnu.org` |
| 15 | `nginx documentation` | `nginx.org` | 30 | `mit license opensource` | `opensource.org` |

---

## 3. Bot-Protected Fetch (`bs bench --bots`)

61 real-world bot-protected sites executed live via `bs bench --bots --delay-ms 1500 --cooldown-aware true --concurrency 2 --json` using BoringSSL TLS/HTTP2 impersonation and the sandboxed QuickJS-NG challenge runner (no headless browser).

- **Overall:** **43 / 61 (70.49%)** batch run · **1.1136 s** median · **3.2257 s** p95 · **36.47 MiB** (`38,244,352` B) Peak RSS

> **Transient note:** The batch run scored `43 / 61 (70.49%)` due to a transient Cloudflare `HTTP 403` on `www.manomano.it/`. A single clean paced fetch verified `https://www.manomano.it/` **PASS** (`fai da te`, HTTP 200), matching the **`44 / 61 (72.13%)`** baseline (`Cloudflare 10/16`).

### Pass Rate by Defense System

| Defense System | Total | Passed | Failed | Pass Rate |
| :--- | :---: | :---: | :---: | :---: |
| **Akamai** | 8 | 8 | 0 | **100.00%** |
| **PerimeterX** | 6 | 6 | 0 | **100.00%** |
| **AWS WAF** | 3 | 3 | 0 | **100.00%** |
| **Anubis** | 3 | 3 | 0 | **100.00%** |
| **In-house** | 8 | 7 | 1 | **87.50%** |
| **Kasada** | 3 | 2 | 1 | **66.67%** |
| **Cloudflare** | 16 | 9 | 7 | **56.25%** |
| **DataDome** | 11 | 5 | 6 | **45.45%** |
| **Imperva** | 2 | 0 | 2 | 0.00% |
| **Fastly** | 1 | 0 | 1 | 0.00% |
| **Total** | **61** | **43** | **18** | **70.49%** |

### Per-Site Results (61 / 61)

<details>
<summary>Expand full 61-site bot-protection matrix</summary>

#### Cloudflare (9 / 16)
| URL | Expected Phrase | Status |
| :--- | :--- | :--- |
| `stackoverflow.com/questions/11227809/...` | `branch prediction` | FAIL (`HTTP 403`) |
| `www.npmjs.com/package/react` | `JavaScript library` | PASS |
| `www.glassdoor.com/Overview/Working-at-Google-EI_IE9079.11,17.htm` | `Google` | PASS |
| `www.crunchbase.com/organization/anthropic` | `Anthropic` | PASS |
| `www.economist.com/the-world-in-brief` | `world in brief` | FAIL (`HTTP 403`) |
| `www.scrapingcourse.com/cloudflare-challenge` | `You bypassed the Cloudflare challenge` | FAIL (`HTTP 403`) |
| `www.indeed.com/jobs?q=python+developer` | `Python Developer` | PASS |
| `medium.com/tag/programming` | `Programming` | PASS |
| `genius.com/Queen-bohemian-rhapsody-lyrics` | `Galileo` | PASS |
| `www.coinbase.com/price/bitcoin` | `About Bitcoin` | PASS |
| `www.trovaprezzi.it/prezzo_ferramenta_scheda_caldaia_baxi.aspx` | `Baxi` | FAIL (`HTTP 403`) |
| `www.idealista.it/` | `appartamenti` | PASS |
| `www.researchgate.net/topic/Machine-Learning` | `Machine Learning` | FAIL (`HTTP 403`) |
| `www.quora.com/What-is-Python` | `programming language` | PASS |
| `www.mediaworld.it/` | `Elettrodomestici` | FAIL (`HTTP 403`) |
| `www.manomano.it/` | `fai da te` | FAIL (`HTTP 403`) |

#### Akamai (8 / 8)
| URL | Expected Phrase | Status |
| :--- | :--- | :--- |
| `www.nike.com/w/mens-shoes-nik1zy7ok` | `Sneakers` | PASS |
| `www.adidas.com/us/men-shoes` | `Shoes` | PASS |
| `www.homedepot.com/b/Tools-Power-Tools/N-5yc1vZc298` | `Power Tools` | PASS |
| `www.ebay.com/sch/i.html?_nkw=lego` | `LEGO` | PASS |
| `www.delta.com/us/en/flight-deals/overview` | `Flight Deals` | PASS |
| `www.washingtonpost.com/technology/` | `Technology` | PASS |
| `www.sec.gov/cgi-bin/browse-edgar?action=getcompany&CIK=0000320193&type=10-K` | `Apple Inc` | PASS |
| `www.idealo.it/` | `Confronta` | PASS |

#### DataDome (5 / 11)
| URL | Expected Phrase | Status |
| :--- | :--- | :--- |
| `www.leboncoin.fr/recherche?text=velo` | `Annonces` | PASS |
| `www.nytimes.com/section/technology` | `Technology` | PASS |
| `www.thefork.com/restaurants/paris-c415144` | `restaurant` | PASS |
| `www.etsy.com/search?q=ceramic+mug` | `mug` | FAIL (`HTTP 403`) |
| `www.tripadvisor.com/Tourism-g187791-Rome_Lazio-Vacations.html` | `Rome` | FAIL (`HTTP 403`) |
| `www.yelp.com/search?find_desc=pizza&find_loc=New+York%2C+NY` | `Pizza` | PASS |
| `www.reuters.com/technology/` | `Technology` | FAIL (`HTTP 401`) |
| `www.g2.com/products/slack/reviews` | `Slack` | FAIL (`HTTP 403`) |
| `www.subito.it/annunci-italia/vendita/usato/?q=caldaia` | `annunci` | PASS |
| `www.leroymerlin.it/` | `Giardino` | FAIL (`HTTP 403`) |
| `www.immobiliare.it/vendita-case/roma/` | `Roma` | FAIL (`HTTP 403`) |

#### PerimeterX (6 / 6)
| URL | Expected Phrase | Status |
| :--- | :--- | :--- |
| `www.zillow.com/seattle-wa/` | `Homes For Sale` | PASS |
| `www.walmart.com/search?q=lego` | `LEGO` | PASS |
| `www.fiverr.com/search/gigs?query=logo+design` | `logo design` | PASS |
| `www.bloomberg.com/quote/AAPL:US` | `Apple` | PASS |
| `seekingalpha.com/symbol/AAPL` | `Apple` | PASS |
| `www.skyscanner.net/flights-to/rome/cheap-flights-to-rome.html` | `Flights to Rome` | PASS |

#### Kasada (2 / 3)
| URL | Expected Phrase | Status |
| :--- | :--- | :--- |
| `arcteryx.com/us/en/c/mens/shell-jackets` | `Jacket` | PASS |
| `www.realestate.com.au/buy/in-sydney,+nsw+2000/list-1` | `Sydney` | PASS |
| `www.chewy.com/b/dog-food-332` | `Dog Food` | FAIL (`HTTP 429`) |

#### AWS WAF (3 / 3)
| URL | Expected Phrase | Status |
| :--- | :--- | :--- |
| `www.imdb.com/title/tt0111161/` | `Shawshank` | PASS |
| `www.trustpilot.com/review/www.amazon.com` | `TrustScore` | PASS |
| `www.redfin.com/city/16163/WA/Seattle` | `Seattle` | PASS |

#### Imperva (0 / 2)
| URL | Expected Phrase | Status |
| :--- | :--- | :--- |
| `www.pokemoncenter.com/category/plush` | `Plush` | FAIL (`missing 'Plush'`) |
| `www.coles.com.au/browse/fruit-vegetables` | `Fruit` | FAIL (`HTTP 403`) |

#### Anubis (3 / 3)
| URL | Expected Phrase | Status |
| :--- | :--- | :--- |
| `lore.kernel.org/lkml/` | `PATCH` | PASS |
| `sourceware.org/bugzilla/describecomponents.cgi?product=glibc` | `libc` | PASS |
| `trac.ffmpeg.org/wiki/Encode/H.264` | `libx264` | PASS |

#### Fastly (0 / 1)
| URL | Expected Phrase | Status |
| :--- | :--- | :--- |
| `www.jstor.org/subject/computerscience` | `Computer Science` | FAIL (`missing 'Computer Science'`) |

#### In-house (7 / 8)
| URL | Expected Phrase | Status |
| :--- | :--- | :--- |
| `www.reddit.com/r/programming/` | `/r/programming/comments/` | PASS |
| `www.linkedin.com/company/microsoft` | `followers` | PASS |
| `www.amazon.com/s?k=mechanical+keyboard` | `results for` | PASS |
| `www.amazon.it/s?k=scheda+caldaia+baxi` | `Baxi` | PASS |
| `www.google.com/search?q=wikipedia` | `wikipedia.org` | FAIL (`missing 'wikipedia.org'`) |
| `www.bing.com/search?q=wikipedia` | `wikipedia.org` | PASS |
| `duckduckgo.com/html/?q=wikipedia` | `wikipedia.org` | PASS |
| `www.expedia.com/Rome-Hotels.d179899.Travel-Guide-Hotels` | `Rome` | PASS |

</details>

---

## 4. How It Compares

Factual baseline comparisons for common agent workloads. Beast Search trades headless browser rendering for low memory footprint, zero API keys, and single-binary startup; browser-based tools remain a better fit when full visual DOM rendering or screenshot verification is required.

| Workload | Beast Search (`bs v0.4.0`) | Typical Alternative Baseline |
| :--- | :--- | :--- |
| **HTML parse + CSS select (5,000 nodes)** | `1.1084 ms` avg (`0.7468 ms` parse, `0.2188 ms` CSS) | `37.70 ms` Python `BeautifulSoup4 + html5lib` (`34.0×` slower) |
| **API key requirement** | Zero keys required for core search, fetch, research, and local tools | Often requires per-provider API keys or hosted credits |
| **Runtime footprint** | `27.774 MiB` binary, `20.28`–`36.47 MiB` Peak RSS | Headless browser stacks typically require hundreds of MiB RAM |

---

## 5. Security, Memory & Verification Summary

| Check | Result | Details |
| :--- | :--- | :--- |
| **`unsafe` Rust audit** | **0 `unsafe {` blocks** | Workspace lint `[workspace.lints.rust] unsafe_code = "forbid"` + `165` crate/module forbid attributes |
| **Dependency vulnerabilities** | **CI-verified** | `cargo-audit` runs in CI (`security-deep.yml`); not installed on local Windows host |
| **Formatting & lints** | **Exit `0`** | `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings` |
| **Automated test suite** | **918 passed, 0 failed, 0 ignored** | 15 workspace crates via `cargo test --workspace --locked`, `0` crashes |
| **SSRF & DNS-rebinding guard** | **Verified** | Rejects 14 non-public IP classes (loopback, RFC1918, link-local, metadata, NAT64), 6 non-HTTP(S) schemes, mixed DNS answers, and disables unverified fallback in `PinnedResolver` |
| **QuickJS-NG challenge sandbox** | **Verified** | Enforces `16 MiB` heap cap against OOM scripts, interrupts infinite loops (`for (;;);`), blocks VM escape probes, enforces same-origin redirects, solves Anubis SHA-256 PoW in `13.0428 ms` |
| **MCP end-to-end suite** | **18 / 18 passed** | `tests/bs_e2e_mcp.ps1`: `stdio` transport (7), Streamable HTTP `/mcp` (8), Bearer auth (3), plus 4-way concurrent stress (`18.54 MiB` Peak RSS) |

**Platform-limited checks:** `Miri` and coverage-guided `cargo-fuzz` (`libFuzzer`) require toolchains that are not natively supported on the Windows MSVC benchmark host. In their place, the standard test suite runs property-based tests and bounded adversarial sandbox cases across all 15 crates.

---

## 6. Reproducible Commands

Build the release binary and run the benchmark and verification suites locally:

```powershell
# Build stripped Fat-LTO release binary
cargo build --release --bin bs

# Measure binary version / startup
./target/release/bs.exe --version

# Run live search benchmark (30 authoritative-domain queries)
./target/release/bs.exe bench --search --json

# Run live bot-protection benchmark (61 sites)
./target/release/bs.exe bench --bots --json

# Run workspace verification gates
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --no-fail-fast

# Run end-to-end MCP suite (Windows PowerShell)
./tests/bs_e2e_mcp.ps1
```

---

License: `AGPL-3.0-only` · Source: [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search)
