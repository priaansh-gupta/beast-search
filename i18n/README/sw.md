<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — Utafutaji wa wavuti wa Rust bila funguo za API, stealth fetch, utafiti wa kina, ununuzi na kuponi, Identity Lookup, na seva ya MCP" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 guides" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Acha kulipa ada za API kwa kila ombi au kuendesha gigabaiti za Chrome isiyo na kichwa (headless) ili tu kutafuta kwenye wavuti.**
**Faili moja ya binari ya Rust ya 26.92 MiB inakupa mtiririko wa kazi 32+ wa utafutaji, utafiti, ununuzi na uchambuzi bila funguo za API — tayari kama programu-jalizi ya Ajenti wa AI, CLI inayojitegemea, na SDK ya lugha nyingi.**

Haihitaji Python, Node.js, Deno, Docker, wala Chromium.

```bash
npx @priaansh-gupta/beast-search   # Endesha mara moja na ufungue kisakinishi shirikishi cha `bs install`
```

**[Usakinishaji wa Haraka](#usakinishaji-wa-haraka-na-kuunganisha-ajenti-wako-wa-ai)** · **[Vipengele](../../FEATURES.md)** · **[Nyaraka (Miongozo 62)](../../docs/README.md)** · **[Vipimo vya Utendaji](../../BENCHMARKS.md)** · **[FAQ](../../FAQ.md)** · **[SDK](#sdk-na-vifurushi)** · **[Usalama na Leseni](#usalama-faragha-na-leseni)**

---

## Jedwali la Vipengele

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Jedwali la vipengele 32 vya Beast Search (16 kushoto, 16 kulia)" width="100%" />
</p>

| Wavuti, AI, Uundaji na Muundo | Mifumo Ikolojia, Ugunduzi na Maisha ya Kila Siku |
| :--- | :--- |
| **Utafutaji wa Wavuti** — Matokeo safi yaliyopangwa kutoka injini nyingi za utafutaji bila funguo za API | **Startups, Wawekezaji na Ruzuku** — Fuatilia uzinduzi mpya, ufadhili unaoendelea, nyaraka za wawekezaji na ruzuku |
| **Stealth Fetch** — Soma kurasa za kisasa zilizolindwa kwa usafi bila kumbukumbu kubwa ya kivinjari | **Matukio, Wauzaji na Wafadhili** — Tafuta kumbi, wauzaji wa ndani, jumuiya za umma na wafadhili wa zamani |
| **Utoaji Mahiri (Smart Extract)** — Geuza kurasa zenye msongamano, PDF, nyaraka na majedwali kuwa Markdown safi | **Ununuzi na Kuponi** — Linganisha bidhaa duniani kote, angalia bei kwa sarafu tofauti na upate ofa halali |
| **Kutambaa na Ramani ya Tovuti** — Gundua muundo mzima wa tovuti, ramani za tovuti na kurasa muhimu kwa sekunde | **API na Viwango vya Bure** — Vinjari API za umma zilizochaguliwa na ujenge msingi wa bure kwa mradi wowote |
| **Utafiti wa Kina** — Pata muhtasari uliopangwa na manukuu kutoka vyanzo vilivyothibitishwa na vipya | **Ubadilishaji (Customizability)** — Ongeza mipasho, saraka na mapendeleo yako bila kuharibu chaguo-msingi |
| **Mtiririko wa Kundi (Batch)** — Unganisha hatua nyingi ili utafiti wa sehemu nyingi ufanyike kwa mkupuo mmoja | **Ajira** — Tafuta waajiri waliothibitishwa, mipasho ya moja kwa moja na bodi za kikanda kwa ulinganifu mahiri |
| **Maono, OCR na Embeddings**\* — Ziada za ndani za hiari za kusoma picha na kuokoa tokeni za AI | **Utafutaji wa Utambulisho** — Kagua majina ya watumiaji ya umma, vikoa, teknolojia na alama za mtandaoni kwa mara moja |
| **Utafutaji wa Ujuzi (Skills)** — Gundua ujuzi wa ajenti na uchanganue hatari kabla haujagusa mfumo wako | **Vyuo Vikuu na Udhamini** — Linganisha shule za kimataifa, udhamini, mitihani ya kuingia na programu za kubadilishana |
| **Nyaraka za Moja kwa Moja** — Pata nyaraka za sasa za mifumo, maktaba na lugha bila kubahatisha | **Makala, Vitabu na Hataza** — Tafuta makala halali za Open Access, vitabu vya umma na hataza za kimataifa |
| **Hifadhidata za Wazi** — Tafuta hifadhidata safi za umma kwa utafiti, uchambuzi na ujifunzaji wa mashine | **Habari na Mielekeo** — Fuatilia habari za kimataifa na za ndani, kalenda za kiuchumi na mada zinazopanda |
| **Vifurushi na Usalama** — Kagua vitegemezi, gundua udhaifu unaojulikana na panga masasisho salama | **Vyombo vya Habari, Muziki na Sauti** — Tafuta picha za bure, video, aikoni, nyimbo, mashairi, redio na sauti |
| **Akili ya Git** — Elewa hazina ngeni haraka kwa ramani za usanifu na uchambuzi wa mabadiliko | **Reddit na Discord** — Fichua mijadala halisi, changamoto za watumiaji na seva za umma zinazofanya kazi |
| **SEO, GEO na AEO** — Tambua mapungufu ya nafasi, utayari wa AI, maneno muhimu na marekebisho ya ufikiaji | **X na Threads** — Fuatilia mazungumzo ya umma, masasisho na mijadala kwenye majukwaa madogo ya blogu |
| **Mifumo ya Muundo** — Nakili rangi, nafasi na tokeni kutoka tovuti zinazofanya kazi kuwa vipimo vilivyo tayari | **YouTube, IG na Facebook** — Tafuta video, manukuu, nakala za sauti na wasifu wa waundaji wa umma |
| **UI na Mandhari** — Chagua kutoka maktaba za vipengele zilizochaguliwa, mandhari na mifumo ya ubadilishaji | **Usafiri, Visa na Ramani** — Chunguza miongozo rasmi ya visa ya serikali na ugunduzi wa maeneo ya ndani |
| **Fonti na Rangi** — Gundua fonti huria, jenga mizani ya uchapaji na kagua paleti zinazofikika kwa urahisi | **Utafutaji wa Faili** — Kagua faili za ndani kwa usalama kwa nakala, metadata, vitisho na gumzo za zamani za AI |

*\*Viungo vya hiari vya **Maono, OCR na Embeddings** vimezimwa kwa chaguo-msingi, havina uzani wa modeli uliojumuishwa, na hurejea salama visipowekwa.*

---

## Vipimo vya Utendaji (Benchmarks)

Nambari zote hapa chini zinatoka kwenye toleo lililothibitishwa la **`v0.3.0`**. Maelezo kamili ya tovuti 61 na amri za kurudia vipimo: [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Kipimo | Matokeo Yaliyothibitishwa `v0.3.0` | Maelezo |
| :--- | :--- | :--- |
| **Ukubwa wa binari** | **`26.916 MiB`** (`28,223,488` B) | Faili moja inayotekelezeka iliyopunguzwa (`bs 0.2.0`) |
| **Kuanza kwa joto (Warm startup)** | **`61.28 ms`** wastani | Majaribio 3 (`59.64`–`90.36 ms`) |
| **Utafutaji wa moja kwa moja (maswali 30)** | **`29 / 30` (`96.67%`)** | `0.7565 s` med, `1.3159 s` p95, `20.57 MiB` RSS |
| **Upakuaji unaolindwa na bot (tovuti 61)** | **`44 / 61` (`72.13%`)** | `1.4579 s` med, `5.1848 s` p95, `41.42 MiB` RSS |
| **Uchanganuzi wa HTML (`bs_5000`)** | **`1.0099 ms`** wastani | **`37.3×`** kwa kasi zaidi kuliko `37.70 ms` ya Python |
| **MCP `discover` (zana 2)** | **Herufi `1,022` za RPC** | `~235` tokeni (**`-96.5%`** dhidi ya orodha kamili) |
| **MCP `lean` (zana 2)** | **Herufi `1,033` za RPC** | `~247` tokeni (hali nyepesi chaguo-msingi) |
| **MCP `full --compact-schemas` (43)** | **Herufi `13,598` za JSON** | `~3,400` tokeni (`-49.6%` dhidi ya orodha kamili) |
| **MCP `full` (zana 43)** | **Herufi `26,993` za JSON** | `~6,748` tokeni (msingi) |
| **Majaribio na usalama** | **`710` yamepita / `0` yameshindwa / `0` yamepuuzwa** | Vitalu `0` vya `unsafe`, `0` CVE zinazojulikana |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Ulinganisho wa utendaji wa Beast Search v0.3.0" width="100%" />
  </picture>
</p>

### Jinsi Inavyolinganishwa

Ulinganisho wa ukweli kati ya mifumo huria na huduma zinazosimamiwa:

| Mbinu | Beast Search (`bs`) | Mfumo Mbadala |
| :--- | :--- | :--- |
| **URL-kwenda-Markdown na Kutambaa** | Binari moja ya Rust ya ndani, bila ada za mikopo, bila Docker | API zinazosimamiwa (mf. Firecrawl) hubadilisha utekelezaji wa ndani na foleni za wingu |
| **Utafutaji wa Ajenti na Utafiti** | Utafutaji wa injini nyingi bila funguo na muhtasari wa hatua 4 | Zana za API (mf. Tavily, Exa, Perplexity) hutoa fahirisi zinazosimamiwa na usanisi wa LLM |
| **Upakuaji wa Kurasa Zilizolindwa** | Uigaji mwepesi wa TLS na kisanduku cha mchanga cha JS (`41.42 MiB` RSS) | Vivinjari visivyo na kichwa (mf. Crawl4AI, Playwright) huendesha Chromium kamili |
| **Utafutaji wa Meta Unaojitegemea** | Injini zilizojengwa ndani ya binari moja, pamoja na usaidizi wa hiari wa SearXNG | SearXNG hutoa kiolesura cha wavuti cha watumiaji wengi na seva ya Python kupitia Docker |
| **Utafutaji wa Utambulisho** | Majina ya watumiaji, vikoa, teknolojia, RDAP, CT na IOC kwa amri moja | Zana maalum (mf. Sherlock, Maigret, Findomain) hujikita kwenye kazi moja tu |
| **Ukaguzi wa SEO, GEO na AEO** | Ugunduzi wa maneno muhimu ya umma, ukaguzi wa kurasa na ufikiaji | Mifumo ya kibiashara (mf. DataForSEO, Ahrefs) huongeza data za clickstream na viungo |
| **Usalama wa Ujuzi wa Ajenti** | Uchanganuzi tuli na uthibitishaji wa SHA-256 kabla ya usakinishaji | Vichanganuzi vya kampuni (mf. Snyk Agent Scan, SkillSpector) huunganisha na dashibodi za sera |

---

## Usakinishaji wa Haraka na Kuunganisha Ajenti Wako wa AI

### 1. Sakinisha CLI

```bash
# Endesha mara moja kupitia npx (Node.js >= 18) au sakinisha kimataifa
npm install -g @priaansh-gupta/beast-search
bs install

# Au sakinisha kutoka crates.io (Rust 1.98+)
cargo install bs-cli
bs install

# Au endesha kontena ndogo ya kusoma tu
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Unganisha IDE Yako ya AI

Endesha `bs install` (au `bs install --dry-run`) kusanidi wateja waliosakinishwa bila kugusa seva nyingine za MCP. Ondoa wakati wowote kwa `bs uninstall`.

| IDE / Ajenti | Usanidi |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` kisha `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (TUI shirikishi ya uchaguzi mwingi) |

### 3. Chagua Hali Yako ya MCP

```bash
bs mcp --mode lean                         # Chaguo-msingi: search + fetch (zana 2)
bs mcp --mode discover                     # Meta-router juu ya zana zote 43 (zana 2, -96.5% herufi)
bs mcp --mode full --compact-schemas       # Zana zote 43 zikiwa zimebanwa (-49.6% herufi)
bs mcp --mode full                         # Orodha kamili ya zana 43
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Kila kosa hurudisha bahasha ya kujiponya iliyopangwa (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) ili wanadamu na ajenti wa AI wapone haraka kwenye jaribio linalofuata.

---

## Usanifu (Architecture)

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Usanifu wa workspace ya Rust yenye crate 14 ya Beast Search" width="100%" />
</p>

---

## Orodha ya Vipengele na Nyaraka

Kila uwezo unakuja na **Muhtasari wa Masoko**, **Rejea ya Kiufundi**, **Mchoro wa usanifu wa Mermaid**, na mifano ya CLI/MCP ya kunakili ndani ya **[`docs/README.md`](../../docs/README.md)** (miongozo `62`):

| Kategoria | Miongozo | Mtiririko Muhimu |
| :--- | :---: | :--- |
| **Wavuti Kuu, Utafiti na Usanidi** | `12` | Utafutaji wa wavuti, stealth fetch, utoaji wa Markdown, kutambaa na ramani ya tovuti, batch DAGs, mapishi ya mtiririko (`recipes/*.json`), utafiti wa kina, overlays maalum, SDK |
| **Uundaji, Usalama na Muundo** | `11` | Nyaraka za moja kwa moja, usanifu wa git, ukaguzi wa vifurushi, usalama wa ujuzi, Identity Lookup, ukaguzi wa SEO/GEO/AEO, mifumo ya muundo, UI, fonti, rangi, API na viwango vya bure |
| **Data, Biashara na Ugunduzi** | `30` | Ununuzi na kuponi, wateja watarajiwa wa umma (`prospects`), utafutaji wa kisheria (`legal`), urejeshaji na usalama wa chakula (`safety`), vikokotoo vya matukio (`events-calc`), ajira, startups, wawekezaji, ruzuku, wafadhili, vyuo vikuu na udhamini, usafiri na visa, makala, vitabu, hataza, hifadhidata, habari, jumuiya, muziki na SFX, vyombo vya habari, ramani na majukwaa ya kijamii |
| **Faili za Ndani, MCP na Uendeshaji** | `9` | Akili ya faili za kusoma tu, ufuatiliaji wa bei na mabadiliko ya kurasa (`watch`), historia ya vipindi vya AI, hali za seva ya MCP, ujuzi wa ajenti, kisakinishi, vipimo vya utendaji, kusasisha kiotomatiki, shell shirikishi |

---

## SDK na Vifurushi

Pachika Beast Search moja kwa moja ndani ya programu, ajenti au mabomba yako ya CI — binari ile ile, wateja wenye aina sahihi, bila kufungwa kwa muuzaji mmoja:

| Mfumo Ikolojia | Kifurushi | Bora Kwa |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([mwongozo](../../docs/sdk.md)) | Wajenzi asilia wenye aina, ndoano, webhook salama za SSRF, au kupachika crate moja kwa moja |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | Mabomba ya AI, mtiririko wa data, na usanidi wa hiari wa sidecar ya ndani |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Huduma za Node.js, programu za wavuti, na zana za ajenti (ESM & CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | Huduma nyepesi za backend zinazofunika CLI ya ndani ya `bs` |
| **npm CLI** | `@priaansh-gupta/beast-search` | Usakinishaji wa papo hapo na uthibitishaji wa moja kwa moja wa SHA-256 (haihitaji Rust toolchain) |

---

## Usalama, Faragha na Leseni

- **Usalama wa Kumbukumbu na Vitegemezi:** `#![forbid(unsafe_code)]` katika crate zote 14 za workspace na `bs-cli/src/main.rs` (vitalu `0` vya `unsafe {`); `cargo-audit` inaripoti **`0` CVE** (tazama [`SECURITY.md`](../../SECURITY.md) kwa dokezo la onyo la muda).
- **Ulinzi wa SSRF na Kufunga DNS:** Inakataa itifaki zisizo za HTTP(S), vitambulisho kwenye URL, `localhost`, IP za faragha/loopback/link-local/CGNAT/ULA za IPv4 & IPv6, NAT64, na 6to4; inafunga IP zilizothibitishwa na kukagua upya kila uelekezaji upya (`MAX_REDIRECTS = 5`).
- **Kisanduku cha Mchanga cha QuickJS-NG Nje ya Mtandao:** `16 MiB` heap, `256 KiB` stack, muda wa `5s`; hakuna ufikiaji wa faili, mtandao, michakato, au env.
- **Mlinzi Rasmi wa Visa Dhidi ya Ulaghai:** `bs visas` inazuia lango kuwa vikoa rasmi vya serikali vilivyothibitishwa na inaepuka ada za zamani zisizosasishwa.
- **`bs local` ya Kusoma Tu:** Imefungwa kwa chaguo-msingi kwenye MCP hadi `allow_local_roots` iwekwe wazi; inazuia `.git`, `.ssh`, `.env*`, na faili za vitambulisho.
- **BYOK ya Hiari kwa Mitandao ya Kijamii Tu:** Siri zinafichwa kwenye kumbukumbu za `Debug`, violezo vya `${...}` visivyowekwa hurejea kwenye hali isiyojulikana, na wasifu wa kivinjari cha kibinafsi hausomwi kamwe.
- **Leseni:** Imechapishwa chini ya **[`AGPL-3.0-only`](../../LICENSE)**. **Leseni Pacha ya Kibiashara** inapatikana kwa mashirika yasiyoweza kutumia `AGPL-3.0-only` (tazama [`CLA.md`](../../CLA.md)). Sifa za data za wahusika wengine za `CC BY 4.0` ziko kwenye [`NOTICE`](../../NOTICE).

---

[Kuchangia](../../CONTRIBUTING.md) · [Kanuni za Maadili](../../CODE_OF_CONDUCT.md) · [Sera ya Usalama](../../SECURITY.md) · [Ufikiaji](../../ACCESSIBILITY.md) · [FAQ](../../FAQ.md) · [Mabadiliko](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Fahirisi ya LLM](../../llms.txt) · [Rejea Kamili ya LLM](../../llms-full.txt)
