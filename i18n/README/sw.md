<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs): Utafutaji wa wavuti wa Rust bila funguo za API, stealth fetch, utafiti wa kina, ununuzi na kuponi, Identity Lookup, na seva ya MCP ya zana 1" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.5.1" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 pure safe-Rust crates" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="1-tool MCP bs_run (53 actions)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 guides" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Acha kulipa ada za API kwa kila ombi au kuendesha gigabaiti za Chrome isiyo na kichwa (headless) ili tu kutafuta kwenye wavuti.**
**Binari moja safi ya Rust salama (`v0.5.1`, MSRV `1.101`) inakupa mtiririko wa kazi 40 wa utafutaji, utafiti, masoko na ujasusi bila funguo za API kama CLI, seva ya MCP ya zana 1 (`bs_run`, `readOnlyHint: true`, vitendo `53` rasmi), na SDK ya lugha 4.**

Haihitaji Python, Node.js, Deno, Docker, wala Chromium. Zero funguo za API za lazima. Wakati wa usakinishaji, `bs` huweka **runtime yake ya ndani iliyofungashwa maalum** (`static-embed` kwa ufahirisi wa kisemantiki kwenye kifaa, `~29 MiB` kwenye diski / `~3.7 MiB` iliyobanwa, iliyothibitishwa kwa SHA-256) ili ufahirisi wa kisemantiki ufanyike **100% ndani kwenye CPU yako** bila maombi yoyote ya wingu na urejeshaji salama nje ya mtandao. Utoaji uliopangwa (`compact-extract`) huendesha vichanganuzi vya kasi vya Rust salama (`JSON-LD`, hydration blobs, majedwali ya HTML, msongamano wa DOM, vitoaji vya PDF/markup) bila kupakua modeli yoyote ya neva ya utoaji.

```bash
npx @priaansh-gupta/beast-search
```

*Huendeshwa mara moja na kuzindua usanidi shirikishi wa `bs install`. Tazama [chaguo zote za usakinishaji](#usakinishaji-wa-haraka-na-kuunganisha-ajenti-wako-wa-ai) kwa Homebrew, Scoop, Cargo, Python (`uvx`), na Docker.*

**[Usakinishaji wa Haraka](#usakinishaji-wa-haraka-na-kuunganisha-ajenti-wako-wa-ai)** · **[Vipengele](../../FEATURES.md)** · **[Nyaraka (Miongozo 68)](../../docs/README.md)** · **[Vipimo vya Utendaji](../../BENCHMARKS.md)** · **[FAQ](../FAQ/sw.md)** · **[SDK](#sdk-na-vifurushi)** · **[Usalama na Leseni](#usalama-faragha-na-leseni)**

---

## Jedwali la Vipengele

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Jedwali la vipengele 40 vya Beast Search (20 kushoto, 20 kulia)" width="100%" />
</p>

| Wavuti Kuu, AI, Uundaji na Muundo | Mifumo Ikolojia, Ugunduzi na Maisha ya Kila Siku |
| :--- | :--- |
| **Utafutaji wa Wavuti**: Matokeo safi yaliyopangwa kutoka injini nyingi za utafutaji bila funguo za API | **Startups, Wawekezaji na Ruzuku**: Fuatilia uzinduzi mpya, ufadhili unaoendelea, nyaraka za wawekezaji na ruzuku |
| **Stealth Fetch**: Soma kurasa za kisasa zilizolindwa kwa usafi bila kumbukumbu kubwa ya kivinjari | **Utafutaji wa Wateja (Lead Finder)**: Fichua ishara za kimaadili za ununuzi za makampuni na jumuiya za B2B/B2C |
| **Utoaji Mahiri (Smart Extract)**: Geuza kurasa zenye msongamano, PDF, nyaraka na majedwali kuwa Markdown | **Matukio, Wauzaji na Wafadhili**: Tafuta kumbi, wauzaji wa ndani, jumuiya za umma na wafadhili wa zamani |
| **Fahirisi ya Nyaraka**: Miti ya sehemu bila embeddings, alama za boilerplate na utoaji safi wa majedwali | **Ununuzi na Kuponi**: Linganisha bidhaa duniani kote, angalia bei kwa sarafu tofauti na upate ofa halali |
| **Kutambaa na Ramani ya Tovuti**: Gundua muundo mzima wa tovuti, ramani za tovuti na kurasa muhimu kwa sekunde | **Sheria na Fedha**: Tafuta sheria rasmi, kanuni, hukumu za mahakama na nyaraka za umma katika mamlaka 7 |
| **Utafiti wa Kina**: Pata muhtasari uliopangwa na manukuu kutoka vyanzo vilivyothibitishwa na vipya | **Usalama wa Mtumiaji**: Kagua urejeshaji wa bidhaa duniani, lebo za dawa, bei na alama za chakula kutoka vyanzo 26 |
| **Mtiririko wa Hatua Nyingi**: Unganisha DAG za hatua 32 na mapishi 10 ya `recipes/*.json` yaliyo tayari | **API, Viwango vya Bure na Mbadala**: Vinjari API za umma zilizochaguliwa na ujenge msingi wa bure kwa mradi wowote |
| **Ufuatiliaji wa Bei na Kurasa**: Fuatilia bei za chini kabisa, kurudi kwa bidhaa na mabadiliko ya JSONPath/CSS ndani | **Masoko ya Dunia, Biashara na Crypto**: Viashiria vya uchumi mkuu, biashara na masoko (`markets` #53) vyenye kanusho la lazima |
| **Akili Kwenye Kifaa**: Ufahirisi wa kisemantiki wa CPU `static-embed` (`~29 MiB` kwenye diski) + utoaji uliopangwa | **Ajira na Kuajiri**: Vichanganuzi vya ATS vya Rust salama, vipimo vya bodi nyingi, JSON-LD, vichujio bila LLM na `bs jobs --analyze` |
| **Utafutaji wa Ujuzi (Skills)**: Gundua ujuzi wa ajenti na uchanganue hatari kabla haujagusa mfumo wako | **Ukaguzi wa Wavuti na Utambulisho**: `bs hunter --site` tuli (vichwa, TLS, DoH DNS, orodha za kuzuia) + alama za mtandaoni |
| **Nyaraka za Moja kwa Moja**: Pata nyaraka za sasa za mifumo, maktaba na lugha bila kubahatisha | **Vyuo Vikuu na Udhamini**: Linganisha shule za kimataifa, udhamini, mitihani ya kuingia na programu za kubadilishana |
| **Hifadhidata za Wazi**: Upangaji upya wa vyanzo vingi, leseni na muhtasari wa HF, na ukaguzi wa ubora | **Makala, Vitabu na Hataza**: arXiv, bioRxiv, medRxiv, Crossref, BibTeX/RIS na leja za asili |
| **Usalama wa Vifurushi na Hitilafu**: `bs vuln`/`cve`/`sec` (NVD 2.0, KEV, EPSS, OSV, GHSA, MITRE) + uhamishaji wa SARIF | **Habari na Mielekeo**: Mipasho ya RSS/Atom kupitia `quick-xml`/`feed-rs` (`bs-social::news`), kalenda na mielekeo |
| **Kichanganuzi cha Usalama**: Sheria tuli za siri, viungo vya OWASP, udhibiti wa tofauti za PR na miundo ya uchambuzi | **Vyombo vya Habari, Muziki na Sauti**: Tafuta picha za bure, video, aikoni, nyimbo, mashairi, redio na sauti |
| **Akili ya Git**: `bs git --anatomy`, ramani za PageRank, ushauri wa ADR na risiti za `estimated_tokens_saved` | **Reddit na Discord**: Fichua mijadala halisi, changamoto za watumiaji na seva za umma zinazofanya kazi |
| **SEO, GEO na AEO**: Tambua mapungufu ya nafasi, utayari wa AI, maneno muhimu na marekebisho ya ufikiaji | **X na Threads**: Fuatilia mazungumzo ya umma, masasisho na mijadala kwenye majukwaa madogo ya blogu |
| **Mifumo ya Muundo**: Nakili rangi, nafasi na tokeni kutoka tovuti zinazofanya kazi kuwa vipimo vilivyo tayari | **YouTube, TikTok na IG**: Vitambulisho vya Shorts/embed/live, `oEmbed`, manukuu na `--media-sidecar` ya hiari |
| **UI na Mandhari**: Chagua kutoka maktaba za vipengele zilizochaguliwa, mandhari na mifumo ya ubadilishaji | **Usafiri, Visa na Ramani**: Chunguza miongozo rasmi ya visa ya serikali na ugunduzi wa maeneo ya ndani |
| **Fonti na Rangi**: Gundua fonti huria, jenga mizani ya uchapaji na kagua paleti zinazofikika kwa urahisi | **Utafutaji wa Faili**: Kagua faili za ndani kwa usalama kwa `grep-searcher`, nakala, metadata, vitisho na gumzo za AI |
| **Nia na Changamoto za Watumiaji**: Fichua mijadala ya nia ya ununuzi, malalamiko na ulinganifu pamoja na uchambuzi wa hisia | **Uchambuzi na Ufuatiliaji**: `bs status --json`, `bs analytics` (`redb`), `bs hook`, na ukaguzi wa vyanzo wa kila wiki |

---

## Vipimo vya Utendaji na Ukweli Uliothibitishwa wa `v0.5.0`

Nambari za mwisho za kipimo za LLVM PGO `bs 0.5.0` zinafuatiliwa katika [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) na [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Kipimo | Matokeo Yaliyothibitishwa `v0.5.0` | Maelezo |
| :--- | :--- | :--- |
| **Workspace na zana** | **crate `14` safi za Rust salama** | MSRV **`1.101`** (Rust `1.101.0`, Edition `2024`, `trim-paths = "object"`) |
| **Majaribio ya kiotomatiki** | **`6,414` Rust (+ `53` doc) + `75` Go/Py/TS = `6,489`** | `0` yameshindwa, `0` yamepuuzwa |
| **Usalama na leseni** | **`0` CVE · `cargo deny` exit `0`** | `#![forbid(unsafe_code)]`, maingizo `96` yaliyothibitishwa ya clone-ledger |
| **Vifurushi vya data (`ruzstd`)** | **Vifurushi `10` vya Tier-A (`636,640 B`)** | Vimebanwa dhidi ya kikomo cha `15 MiB` (`4.05%`) |
| **MCP `bs_run` (maombi 200)** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | Zana `1` (vitendo `53`), `11.71 MiB` RSS, makosa `0` |
| **Kuanza baridi na faili (PGO `v0.5.0`)** | **`53.74 ms` wastani (`--version`)** | `55.86 ms` `status --json`, `44.74 MiB` (`46,909,440` B), `0.10%` mkengeuko 1k req |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Ulinganisho wa utendaji wa Beast Search v0.5.0" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### Wakati wa Kuoanisha / Jinsi Inavyolinganishwa

Ulinganisho wa ukweli kati ya mifumo huria na huduma zinazosimamiwa:

| Mbinu | Beast Search (`bs`) | Mfumo Mbadala |
| :--- | :--- | :--- |
| **URL-kwenda-Markdown na Kutambaa** | Binari moja ya Rust ya ndani, bila ada za mikopo, bila Docker | API zinazosimamiwa (mf. Firecrawl) hubadilisha utekelezaji wa ndani na foleni za wingu |
| **Utafutaji wa Ajenti na Utafiti** | Utafutaji wa injini nyingi bila funguo na muhtasari wa hatua 4 | Zana za API (mf. Tavily, Exa, Perplexity) hutoa fahirisi zinazosimamiwa na usanisi wa LLM |
| **Upakuaji wa Kurasa Zilizolindwa** | Uigaji mwepesi wa TLS na kisanduku cha mchanga cha JS | Vivinjari visivyo na kichwa (mf. Crawl4AI, Playwright) huendesha Chromium kamili |
| **Utafutaji wa Meta Unaojitegemea** | Injini zilizojengwa ndani ya binari moja, pamoja na usaidizi wa hiari wa SearXNG | SearXNG hutoa kiolesura cha wavuti cha watumiaji wengi na seva ya Python kupitia Docker |
| **Utafutaji wa Utambulisho** | Majina ya watumiaji, vikoa, teknolojia, RDAP, CT na IOC kwa amri moja | Zana maalum (mf. Sherlock, Maigret, Findomain) hujikita kwenye kazi moja tu |
| **Ukaguzi wa SEO, GEO na AEO** | Ugunduzi wa maneno muhimu ya umma, ukaguzi wa kurasa na ufikiaji | Mifumo ya kibiashara (mf. DataForSEO, Ahrefs) huongeza data za clickstream na viungo |
| **Usalama wa Ujuzi wa Ajenti** | Uchanganuzi tuli na uthibitishaji wa kuzuia mabadiliko kabla ya usakinishaji | Vichanganuzi vya kampuni (mf. Snyk Agent Scan, SkillSpector) huunganisha na dashibodi za sera |
<!-- sanitize:comparison-end -->

---

## Usakinishaji wa Haraka na Kuunganisha Ajenti Wako wa AI

### 1. Sakinisha CLI

**npm (Node.js ≥ 18):**

```bash
npm install -g @priaansh-gupta/beast-search && bs install
```

**macOS / Linux (Homebrew):**

```bash
brew install priaansh-gupta/search/beast-search
```

**Windows (Scoop):**

```bash
scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search
```

**Binari ya Rust iliyojengwa tayari (Cargo Binstall):**

```bash
cargo binstall bs-cli
```

**Kizindua cha Python (bila Rust/Node):**

```bash
uvx --from beast-search-cli bs --version
```

**Docker (kontena ya kusoma tu):**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Unganisha IDE Yako ya AI

Endesha `bs install` (au `bs install --dry-run`) kusanidi wateja waliosakinishwa bila kugusa seva nyingine za MCP. Ondoa wakati wowote kwa `bs uninstall`.

<!-- sanitize:comparison-start -->
| IDE / Ajenti | Usanidi |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` kisha `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (TUI shirikishi ya uchaguzi mwingi) |
<!-- sanitize:comparison-end -->

### 3. Endesha Seva ya MCP ya Zana 1 (`bs_run`)

```bash
bs mcp                                                                            # stdio: zana 1 (bs_run, vitendo 53)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

Kila kosa hurudisha bahasha ya kujiponya iliyopangwa (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) ili wanadamu na ajenti wa AI wapone haraka kwenye jaribio linalofuata.

---

## Usanifu (Architecture)

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Usanifu wa workspace ya Rust yenye crate 14 salama ya Beast Search" width="100%" />
</p>

---

## Orodha ya Vipengele na Nyaraka

Kila uwezo unakuja na mwongozo ndani ya **[`docs/README.md`](../../docs/README.md)** (nyaraka `68` za Markdown):

| Kategoria | Miongozo | Mtiririko Muhimu |
| :--- | :---: | :--- |
| **Wavuti Kuu, Utafiti na Usanidi** | `12` | Utafutaji wa wavuti, stealth fetch, utoaji wa Markdown, kutambaa na ramani ya tovuti, batch DAGs, mapishi ya mtiririko (`recipes/*.json`), utafiti wa kina, overlays maalum, SDK |
| **Uundaji, Usalama na Muundo** | `11` | Nyaraka za moja kwa moja, usanifu wa git, ukaguzi wa vifurushi, usalama wa ujuzi, Identity Lookup, ukaguzi wa SEO/GEO/AEO, mifumo ya muundo, UI, fonti, rangi, API na viwango vya bure |
| **Data, Masoko, Biashara na Ugunduzi** | `31` | Ununuzi na kuponi, Lead Finder (`prospects`), utafutaji wa kisheria (`legal`), Consumer Safety (`safety`), masoko ya dunia (`markets` #53), ajira, startups, wawekezaji, ruzuku, wafadhili, vyuo vikuu na udhamini, usafiri na visa, makala, vitabu, hataza, hifadhidata, habari, jumuiya, muziki na SFX, vyombo vya habari, ramani na majukwaa ya kijamii |
| **Faili za Ndani, MCP, Uendeshaji na Jukwaa** | `14` | Akili ya faili za kusoma tu, ufuatiliaji (`watch`), vipindi vya AI, MCP ya zana 1 `bs_run`, ujuzi uliounganishwa (`1` + marejeo `7`), kisakinishi, vipimo vya utendaji, kusasisha kiotomatiki, shell, [`auth`](../../docs/auth.md), [`analytics`](../../docs/analytics.md), [`hooks`](../../docs/hooks.md), [`runtime`](../../docs/runtime.md), [`monitoring`](../../docs/monitoring.md) |

---

## SDK na Vifurushi

| Mfumo Ikolojia | Kifurushi | Bora Kwa |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.1"` ([mwongozo](../../docs/sdk.md)) | Wajenzi asilia wenye aina, ndoano, webhook salama za SSRF, au kupachika crate moja kwa moja |
| **Python** | [`beast-search`](../../sdk/python/) (`pip install beast-search`) | Mabomba ya AI yenye aina na mtiririko wa data |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/) (`uvx --from beast-search-cli bs`) | Kizindua cha binari kilichothibitishwa na SHA-256 (haihitaji Rust/Node) |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/) (`npm install @priaansh-gupta/beast-search-sdk`) | SDK ya ESM bila vitegemezi kwa huduma za Node.js, programu za wavuti na zana za ajenti |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.1) | Huduma nyepesi za backend zinazofunika CLI ya ndani ya `bs` |
| **npm CLI** | `@priaansh-gupta/beast-search` | Usakinishaji wa papo hapo na uthibitishaji wa moja kwa moja wa SHA-256 (haihitaji Rust toolchain) |

---

## Usalama, Faragha na Leseni

- **Usalama wa Kumbukumbu na Vitegemezi:** `#![forbid(unsafe_code)]` katika crate zote `14` za workspace na `bs-cli/src/main.rs` (vitalu `0` vya `unsafe {`); `cargo audit` inaripoti **udhaifu `0`**, `cargo deny` exit `0` (tazama [`SECURITY.md`](../../SECURITY.md)).
- **Chaguo-msingi Zilizofungwa kwa Usalama:** `allow_local_roots = []` katika kila kitendo cha MCP cha njia ya ndani pamoja na kuzuia uchafuzi kwa kila zana kwenye `batch`; `bs auth` iliyofungwa ya OS keyring (`KEYRING_UNAVAILABLE` isipokuwa `--accept-tos --allow-plaintext-auth-file` imewekwa wazi).
- **Ulinzi wa SSRF na Kufunga DNS:** Inakataa itifaki zisizo za HTTP(S), vitambulisho kwenye URL, `localhost`, IP za faragha/loopback/link-local/CGNAT/ULA za IPv4 & IPv6, NAT64, na 6to4; inafunga IP zilizothibitishwa na kukagua upya kila uelekezaji upya (`MAX_REDIRECTS = 5`).
- **Kisanduku cha Mchanga cha QuickJS-NG Nje ya Mtandao:** `16 MiB` heap, `256 KiB` stack, muda wa `5s`; hakuna ufikiaji wa faili, mtandao, michakato, au env.
- **Mlinzi Rasmi wa Visa Dhidi ya Ulaghai:** `bs visas` inazuia lango kuwa vikoa rasmi vya serikali vilivyothibitishwa na inaepuka ada za zamani zisizosasishwa.
- **Leseni:** Imechapishwa chini ya **[`AGPL-3.0-only`](../../LICENSE)**. **Leseni Pacha ya Kibiashara** inapatikana kwa mashirika yasiyoweza kutumia `AGPL-3.0-only` (tazama [`CLA.md`](../../CLA.md)).

---

[Kuchangia](../../CONTRIBUTING.md) · [Kanuni za Maadili](../../CODE_OF_CONDUCT.md) · [Utawala](../../GOVERNANCE.md) · [Wadumishaji](../../MAINTAINERS.md) · [Sera ya Usalama](../../SECURITY.md) · [Ufikiaji](../../ACCESSIBILITY.md) · [Kusasasisha](../../UPGRADING.md) · [FAQ](../FAQ/sw.md) · [Mabadiliko](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Fahirisi ya LLM](../../llms.txt) · [Rejea Kamili ya LLM](../../llms-full.txt)
