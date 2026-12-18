# Beast Search (`bs`) Test & Benchmark Suite

This document records the test coverage and empirical **LLVM PGO + Fat LTO** verification results for **Beast Search (`bs`)**. Live host benchmarks were captured unmocked on Windows `x86_64` (`v0.1.0` baseline).

## Summary Scorecard

| Suite | Scope | Measured Result | Peak RSS / Size |
| :--- | :--- | :--- | :--- |
| **Workspace Tests (`v0.1.5`)** | 10 crates, 36 suites (`cargo test --workspace -j 2`, incl. doctests) | **177 passed, 0 failed** (`1` ignored live gate) | `0` unsafe blocks |
| **`bs bench --bots` (`v0.1.0` baseline)** | 61 bot-protected sites (`fixtures/bots_sites.json`) | **44 / 61 (72.13%)**, `0.9678s` med, `3.5528s` p95 | **32.52 MiB** (`34,103,296` B) |
| **`bs bench --search` (`v0.1.0` baseline)** | 30 authoritative-domain queries | **30 / 30 (100.0%)**, `0.6750s` med, `0.8100s` p95 | **18.70 MiB** (`19,611,648` B) |
| **4-Way Concurrent MCP + Anubis** | Simultaneous `search` + 3 live `fetch`es over HTTP MCP | **4 / 4 HTTP 200** | **18.54 MiB** (`19,443,712` B) |
| **`tests/bs_e2e_mcp.ps1` (`v0.1.0` baseline)** | `stdio` + Streamable HTTP + Bearer Auth E2E | **18 passed, 0 failed** (`989`-char lean schema in `v0.1.5`) | `12.00 MiB` static binary |
| **`bs_5000` Benchmark** | 5,000 nested `.item` HTML nodes (100 iterations) | **0.6316 ms avg** (`0.6346 ms` parse, `0.1000 ms` CSS) | `59.7x` vs `37.70 ms` Python |
| **600-Page Crawl (`bs-crawl`)** | Bounded frontier + `redb` + streaming export | **100% bounded completion** | **33.41 MiB** (`< 100 MiB` cap) |

---

## 1. Historical `v0.1.0` 7-Crate Breakdown (`70` Tests + `38` Doctests)

> For `v0.1.5`, the workspace expanded to **10 crates** (adding `bs-social`, `bs-dev`, and unified `bs-local`), passing **177** unit, integration, and doc tests across **36** suites with `0` failures (`1` live network test ignored).

| Crate | Unit & Integration Tests | Doctests | Key Verified Behaviors |
| :--- | :---: | :---: | :--- |
| `bs-core` | 16 | 9 | SSRF IP/DNS pinning, BoringSSL impersonation, redirect loop, 2 MiB cutoff, Singleflight, `TokenBucket`, link-preview fallbacks |
| `bs-extract` | 11 | 5 | `html5ever` parsing, React `$RC`/`$RS` hydration, 8/8 Markdown parity, CSS/text/regex selection, `redb` adaptive relocation, property fuzzing |
| `bs-challenge` | 9 | 7 | `bot_check` form/cookie solve, `Array`/`Uint8Array` OOM abort (`16 MiB`), `for(;;);` interrupt, VM escape isolation, Anubis PoW (`13.04 ms`), 2-round replay |
| `bs-search` | 12 (+1 ignored) | 4 | DDG/Bing/Yahoo/Startpage/Mojeek/Wikipedia parsers, redirect unwrapping, URL canonicalization, RRF (`k=60`), 60s circuit breakers, `!!` refusal |
| `bs-crawl` | 12 | 5 | `5,000`-URL in-memory cap + `redb` spill, `AutoThrottle`, `Retry-After`, RFC 9309 `robots.txt`, idempotent pause/resume, `< 100 MiB` 600-page RSS |
| `bs-mcp` | 6 | 6 | JSON-RPC 2.0 protocol matrix, lean `930`-char schema, `stdio` early-EOF drain, `40,000`-char chunking, 16p/4 MiB LRU, HTTP `202`/`401`/`403`/`405` & rate limits |
| `bs-cli` | 4 | 2 | `clap` subcommands, `install-mcp` config preservation across 5 clients, percentile stats, compiled `bs.exe` stdio E2E |

---

## 2. `bs bench --bots` — 61-Site Bot-Detection Matrix

Executed live via `bs bench --bots --json` against [`fixtures/bots_sites.json`](../fixtures/bots_sites.json) (61 sites across 10 defense categories).

### Summary by Defense System

| Defense System | Total | Passed | Failed | Pass Rate |
| :--- | :---: | :---: | :---: | :---: |
| **Cloudflare** | 16 | 9 | 7 | 56.25% |
| **Akamai** | 8 | 8 | 0 | **100.00%** |
| **DataDome** | 11 | 6 | 5 | 54.55% |
| **PerimeterX** | 6 | 6 | 0 | **100.00%** |
| **Kasada** | 3 | 2 | 1 | 66.67% |
| **AWS WAF** | 3 | 3 | 0 | **100.00%** |
| **Imperva** | 2 | 0 | 2 | 0.00% |
| **Anubis** | 3 | 3 | 0 | **100.00%** |
| **Fastly** | 1 | 0 | 1 | 0.00% |
| **In-house** | 8 | 7 | 1 | 87.50% |
| **Total** | **61** | **44** | **17** | **72.13%** |

### Full Per-Site Results (61 / 61)

#### Cloudflare (9 / 16 Passed)
| URL | Expected Phrase | Measured Status |
| :--- | :--- | :--- |
| `https://stackoverflow.com/questions/11227809/why-is-processing-a-sorted-array-faster-than-processing-an-unsorted-array` | `branch prediction` | FAIL (`HTTP 403`) |
| `https://www.npmjs.com/package/react` | `JavaScript library` | PASS |
| `https://www.glassdoor.com/Overview/Working-at-Google-EI_IE9079.11,17.htm` | `Google` | PASS |
| `https://www.crunchbase.com/organization/anthropic` | `Anthropic` | FAIL (`HTTP 403`) |
| `https://www.economist.com/the-world-in-brief` | `world in brief` | FAIL (`HTTP 403`) |
| `https://www.scrapingcourse.com/cloudflare-challenge` | `You bypassed the Cloudflare challenge` | FAIL (`HTTP 403`) |
| `https://www.indeed.com/jobs?q=python+developer` | `Python Developer` | PASS |
| `https://medium.com/tag/programming` | `Programming` | PASS |
| `https://genius.com/Queen-bohemian-rhapsody-lyrics` | `Galileo` | PASS |
| `https://www.coinbase.com/price/bitcoin` | `About Bitcoin` | PASS |
| `https://www.trovaprezzi.it/prezzo_ferramenta_scheda_caldaia_baxi.aspx` | `Baxi` | FAIL (`HTTP 403`) |
| `https://www.idealista.it/` | `appartamenti` | PASS |
| `https://www.researchgate.net/topic/Machine-Learning` | `Machine Learning` | FAIL (`HTTP 403`) |
| `https://www.quora.com/What-is-Python` | `programming language` | PASS |
| `https://www.mediaworld.it/` | `Elettrodomestici` | FAIL (`HTTP 403`) |
| `https://www.manomano.it/` | `fai da te` | PASS |

#### Akamai (8 / 8 Passed)
| URL | Expected Phrase | Measured Status |
| :--- | :--- | :--- |
| `https://www.nike.com/w/mens-shoes-nik1zy7ok` | `Sneakers` | PASS |
| `https://www.adidas.com/us/men-shoes` | `Shoes` | PASS |
| `https://www.homedepot.com/b/Tools-Power-Tools/N-5yc1vZc298` | `Power Tools` | PASS |
| `https://www.ebay.com/sch/i.html?_nkw=lego` | `LEGO` | PASS |
| `https://www.delta.com/us/en/flight-deals/overview` | `Flight Deals` | PASS |
| `https://www.washingtonpost.com/technology/` | `Technology` | PASS |
| `https://www.sec.gov/cgi-bin/browse-edgar?action=getcompany&CIK=0000320193&type=10-K` | `Apple Inc` | PASS |
| `https://www.idealo.it/` | `Confronta` | PASS |

#### DataDome (6 / 11 Passed)
| URL | Expected Phrase | Measured Status |
| :--- | :--- | :--- |
| `https://www.leboncoin.fr/recherche?text=velo` | `Annonces` | PASS |
| `https://www.nytimes.com/section/technology` | `Technology` | PASS |
| `https://www.thefork.com/restaurants/paris-c415144` | `restaurant` | PASS |
| `https://www.etsy.com/search?q=ceramic+mug` | `mug` | FAIL (`HTTP 403`) |
| `https://www.tripadvisor.com/Tourism-g187791-Rome_Lazio-Vacations.html` | `Rome` | FAIL (`HTTP 403`) |
| `https://www.yelp.com/search?find_desc=pizza&find_loc=New+York%2C+NY` | `Pizza` | PASS |
| `https://www.reuters.com/technology/` | `Technology` | PASS |
| `https://www.g2.com/products/slack/reviews` | `Slack` | FAIL (`HTTP 403`) |
| `https://www.subito.it/annunci-italia/vendita/usato/?q=caldaia` | `annunci` | PASS |
| `https://www.leroymerlin.it/` | `Giardino` | FAIL (`HTTP 403`) |
| `https://www.immobiliare.it/vendita-case/roma/` | `Roma` | FAIL (`HTTP 403`) |

#### PerimeterX (6 / 6 Passed)
| URL | Expected Phrase | Measured Status |
| :--- | :--- | :--- |
| `https://www.zillow.com/seattle-wa/` | `Homes For Sale` | PASS |
| `https://www.walmart.com/search?q=lego` | `LEGO` | PASS |
| `https://www.fiverr.com/search/gigs?query=logo+design` | `logo design` | PASS |
| `https://www.bloomberg.com/quote/AAPL:US` | `Apple` | PASS |
| `https://seekingalpha.com/symbol/AAPL` | `Apple` | PASS |
| `https://www.skyscanner.net/flights-to/rome/cheap-flights-to-rome.html` | `Flights to Rome` | PASS |

#### Kasada (2 / 3 Passed)
| URL | Expected Phrase | Measured Status |
| :--- | :--- | :--- |
| `https://arcteryx.com/us/en/c/mens/shell-jackets` | `Jacket` | PASS |
| `https://www.realestate.com.au/buy/in-sydney,+nsw+2000/list-1` | `Sydney` | PASS |
| `https://www.chewy.com/b/dog-food-332` | `Dog Food` | FAIL (`HTTP 429`) |

#### AWS WAF (3 / 3 Passed)
| URL | Expected Phrase | Measured Status |
| :--- | :--- | :--- |
| `https://www.imdb.com/title/tt0111161/` | `Shawshank` | PASS |
| `https://www.trustpilot.com/review/www.amazon.com` | `TrustScore` | PASS |
| `https://www.redfin.com/city/16163/WA/Seattle` | `Seattle` | PASS |

#### Imperva (0 / 2 Passed)
| URL | Expected Phrase | Measured Status |
| :--- | :--- | :--- |
| `https://www.pokemoncenter.com/category/plush` | `Plush` | FAIL (`missing 'Plush'`) |
| `https://www.coles.com.au/browse/fruit-vegetables` | `Fruit` | FAIL (`missing 'Fruit'`) |

#### Anubis (3 / 3 Passed)
| URL | Expected Phrase | Measured Status |
| :--- | :--- | :--- |
| `https://lore.kernel.org/lkml/` | `PATCH` | PASS |
| `https://sourceware.org/bugzilla/describecomponents.cgi?product=glibc` | `libc` | PASS |
| `https://trac.ffmpeg.org/wiki/Encode/H.264` | `libx264` | PASS |

#### Fastly (0 / 1 Passed)
| URL | Expected Phrase | Measured Status |
| :--- | :--- | :--- |
| `https://www.jstor.org/subject/computerscience` | `Computer Science` | FAIL (`missing 'Computer Science'`) |

#### In-house (7 / 8 Passed)
| URL | Expected Phrase | Measured Status |
| :--- | :--- | :--- |
| `https://www.reddit.com/r/programming/` | `/r/programming/comments/` | PASS |
| `https://www.linkedin.com/company/microsoft` | `followers` | PASS |
| `https://www.amazon.com/s?k=mechanical+keyboard` | `results for` | PASS |
| `https://www.amazon.it/s?k=scheda+caldaia+baxi` | `Baxi` | PASS |
| `https://www.google.com/search?q=wikipedia` | `wikipedia.org` | FAIL (`missing 'wikipedia.org'`) |
| `https://www.bing.com/search?q=wikipedia` | `wikipedia.org` | PASS |
| `https://duckduckgo.com/html/?q=wikipedia` | `wikipedia.org` | PASS |
| `https://www.expedia.com/Rome-Hotels.d179899.Travel-Guide-Hotels` | `Rome` | PASS |

---

## 3. `bs bench --search` — 30-Query Authoritative-Domain Suite

Executed via `bs bench --search --json` (also wired as `cargo test -p bs-search --test live_search_30 -- --ignored`). Each query must return its expected authoritative domain in the top 5 RRF-fused results.

- **Measured (LLVM PGO):** `30 / 30` (`100.0%`), median `0.6750s`, p95 `0.8100s`, Peak RSS `18.70 MiB` (`19,611,648` bytes).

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

## 4. `bs_5000` — 5,000-Node HTML Parse & CSS Selection Benchmark

Source: [`crates/bs-extract/benches/bs_5000.rs`](../crates/bs-extract/benches/bs_5000.rs) against [`fixtures/bs_5000_nodes.html`](../fixtures/bs_5000_nodes.html) (5,000 nested `.item` nodes, 100 release iterations).

- **Combined Parse + `.item` CSS Select + Text Extraction (LLVM PGO):** **`0.6316 ms` avg**
  - `Selector::parse`: `0.6346 ms`
  - `sel.css_texts(".item")` (5,000 elements): `0.1000 ms`
- **Comparison:** `59.7×` faster than the `37.70 ms` Python (`BS4 + html5lib`) baseline.

---

## 5. SSRF Guard & IP-Pinning Matrix

Source: [`crates/bs-core/tests/ssrf.rs`](../crates/bs-core/tests/ssrf.rs) & [`fixtures/ssrf_cases.json`](../fixtures/ssrf_cases.json).

- **14 Rejected Non-Public URLs (`NonPublicAddress`):** `127.0.0.1`, `localhost:8080`, `10.0.0.1`, `172.17.0.1`, `192.168.1.1`, `169.254.169.254/latest/meta-data/`, `100.64.0.1`, `224.0.0.1`, `0.0.0.0`, `[::1]`, `[::ffff:127.0.0.1]`, `[fe80::1]`, `[64:ff9b::7f00:1]`, `[64:ff9b::a9fe:a9fe]`.
- **4 Accepted Public IPs:** `93.184.215.14`, `2606:4700:4700::1111`, `::ffff:8.8.8.8`, `64:ff9b::808:808`.
- **6 Rejected Non-HTTP(S) URLs (`InvalidUrl`):** `file:///etc/passwd`, `ftp://example.com/`, `example.com`, `http:///path`, `http://example.com:99999/`, empty string `""`.
- **DNS-Rebinding & Dual-Stack Pinning:** Verifies IPv4-first socket sorting, rejects mixed public+loopback DNS answers, and disables unverified fallback to system DNS inside `PinnedResolver`.

---

## 6. QuickJS-NG Challenge Sandbox Tests

Source: [`crates/bs-challenge/tests/challenge.rs`](../crates/bs-challenge/tests/challenge.rs) & [`fixtures/challenge_cases.json`](../fixtures/challenge_cases.json).

- **`solves_bot_check_fixture`:** Executes `DOMContentLoaded` async handler, populates hidden `<input>`, captures `document.cookie`, and extracts `GET https://site.test/checked?solution=abab`.
- **`aborts_array_and_typed_array_oom_scripts`:** Enforces `16 MiB` QuickJS heap cap (`set_memory_limit`) against unbounded `Array(1e6)` and `Uint8Array(5e7)` allocation loops without destabilizing the host process.
- **`aborts_infinite_loop_on_timeout`:** Interrupts `for (;;);` via `set_interrupt_handler` within the configured deadline (`< 2,000 ms` on a `200 ms` budget).
- **`blocks_vm_escape_probe_fs_and_network`:** Confirms `document.constructor.constructor("return globalThis")()` exposes zero filesystem, network, or process APIs.
- **`solves_offline_anubis_sha256_pow_under_100ms`:** Solves a SHA-256 Proof-of-Work challenge using native Rust `sha2` WebCrypto in **`13.0428 ms`** (release).
- **`enforces_same_origin_and_supports_browser_shims` & `replays_challenge_rounds_preserving_original_url`:** Suppresses cross-origin redirects, validates `history.replaceState`, `URLSearchParams`, `atob`/`btoa`, `SHA-512`, `getRandomValues`, `canvas`, `matchMedia`, `Intl`, `performance.now`, bounded `setTimeout`, and 2-round cookie-preserving replay.

---

## 7. `tests/bs_e2e_mcp.ps1` — 18-Check End-to-End MCP Suite

Source: [`tests/bs_e2e_mcp.ps1`](../tests/bs_e2e_mcp.ps1) (`18 passed, 0 failed` against `target\release\bs.exe`).

1. **`stdio` transport (7 checks):** `initialize` (`name: "beast-search"`), pure JSON-RPC on `stdout` (`0` non-JSON lines), lean `tools/list` (`2` tools, **`930` chars** `<= 1,100`), live `search("wikipedia")`, live `fetch("https://example.com/")` (`# Example Domain`), SSRF rejection (`http://192.168.1.1/`), `!!` shortcut rejection (`!!w wikipedia`), and early-stdin-EOF drain while in-flight tool calls finish.
2. **Streamable HTTP `/mcp` (8 checks):** `initialize` (`protocolVersion: "2025-11-25"`), `notifications/initialized` -> `202 Accepted`, live `search`, live `fetch`, `GET` -> `405 Method Not Allowed`, `DELETE` -> `405 Method Not Allowed`, cross-origin `Origin` -> `403 Forbidden`, live Reddit bot check (`/r/programming/comments/`).
3. **HTTP Bearer Auth (3 checks):** missing `Authorization` -> `401 Unauthorized`, wrong Bearer token -> `401 Unauthorized`, valid Bearer token -> `200 OK`.
4. **4-Way Concurrent Stress:** Simultaneous `search` + `lore.kernel.org/lkml/` + `trac.ffmpeg.org/wiki/Encode/H.264` + `reddit.com/r/programming/` returned `200, 200, 200, 200` at **`18.54 MiB` Peak RSS**.
