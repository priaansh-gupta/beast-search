# Maswali Yanayoulizwa Mara kwa Mara kuhusu Beast Search (`bs`) — FAQ

Rejea ya moja kwa moja kwa wasanidi programu, timu, na ajenti wa AI wanaotumia Beast Search (`bs`) `v0.4.0`.

Rudi kwa [README.md](../../README.md) · [Fahirisi ya Nyaraka](../../docs/README.md) · [Vipengele](../../FEATURES.md) · [Vipimo vya Utendaji](../../BENCHMARKS.md) · [Usakinishaji](../../INSTALLATION.md)

---

## 1. Usakinishaji na Mazingira ya Uendeshaji

### Ninawezaje kusakinisha Beast Search (`bs`) kwa `npx`, `npm`, `cargo`, au Docker?

Endesha `npx @priaansh-gupta/beast-search` (Node.js 18+) ili kuanza mara moja na kufungua kisakinishi shirikishi cha `bs install`. Unaweza pia kusakinisha kimataifa kupitia `npm install -g @priaansh-gupta/beast-search`, kujenga kutoka msimbo chanzo kwa `cargo install bs-cli` (Rust 1.98+), kupakua kutoka GitHub Releases, au kuendesha `ghcr.io/priaansh-gupta/beast-search:latest`. Tazama [INSTALLATION.md](../../INSTALLATION.md).

### Je, `bs` inahitaji Python, Node.js, Deno, Docker, au Chromium wakati wa uendeshaji?

Hapana. Binari ya `bs` inajitegemea na inafanya kazi bila Python, Node.js, Deno, Docker, wala Chromium isiyo na kichwa. Inatumia uigaji wa TLS wa BoringSSL na kisanduku cha mchanga cha QuickJS-NG nje ya mtandao.

### Binari ya `bs` ina ukubwa gani na inaanza kwa kasi gani?

Binari ya `bs.exe` (`v0.4.0`) ya Fat-LTO ina ukubwa wa `27.774 MiB` (`29,123,072` baiti) na wastani wa kuanza (warm startup) wa `93.57 ms` (`bs --version`, majaribio 5 kati ya `86.45` na `130.43 ms`).

### Ni IDE zipi za AI na wateja wa MCP ambao `bs install` husanidi kiotomatiki?

`bs install` hutambua na kusanidi Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline, na Zed. Huonyesha tu wateja waliotambuliwa kwenye mashine yako.

### Ninawezaje kukagua mabadiliko ya usanidi wa IDE kwa `bs install --dry-run`?

Endesha `bs install --dry-run` (au `bs install-mcp --dry-run`) kuona maingizo ya MCP yatakayoongezwa au kusasishwa bila kuandika faili yoyote. Baada ya kukagua, endesha `bs install`.

### Ninawezaje kuondoa `bs` bila kubadilisha seva nyingine za MCP?

Endesha `bs uninstall` (au `bs uninstall-mcp`). Huondoa ingizo la `beast-search` pekee na kuacha seva nyingine za MCP na maoni bila kuguswa.

### Ninawezaje kuendesha kontena ndogo ya GHCR ya kusoma tu kwa `bs mcp`?

Endesha `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`. Ongeza `--mode discover` kwa ugunduzi wa zana zote 43.

### Ninawezaje kuangalia na kusakinisha masasisho kwa `bs update --check`?

Endesha `bs update --check` kukagua toleo jipya kwenye GitHub Releases bila kubadilisha binari. Endesha `bs update` kupakua na kusasisha.

---

## 2. Ahadi ya Bila Funguo za API na BYOK ya Hiari

### Ni amri zipi za Beast Search zinazofanya kazi bure kabisa bila funguo za API?

Utafutaji wa wavuti, stealth fetch, utoaji wa maudhui, kutambaa, ramani ya tovuti, utafiti wa kina wa hatua 4, `Shopping & Coupons` (`bs shop`, `bs deals`), uchanganuzi wa usalama wa ujuzi, `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), nyaraka za wasanidi, ukaguzi wa vifurushi, `Papers, Books & Patents` (OA halali), hifadhidata, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, mipasho 258 ya habari, `Media, Music & Sound`, `Fonts & Colors`, vipimo vya muundo, ukaguzi wa `SEO`/`GEO`/`AEO`/`a11y`, na akili ya faili za ndani ya kusoma tu — vyote vinafanya kazi bila funguo za API.

### Tokeni za hiari za BYOK zinahitajika lini?

Tokeni za Bring-Your-Own-Key (BYOK) hazihitajiki kamwe kwa utafutaji wa msingi. Zinahitajika tu kwa ufikiaji wa kina kwenye mitandao ya kijamii yenye vizuizi vikali (X, LinkedIn, Instagram, TikTok, Reddit OAuth) au watoa huduma wa kibiashara wa vyombo vya habari (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab).

### Ninawezaje kupitisha funguo za hiari kwa usalama bila kuzibandika kwenye gumzo?

Tumia sehemu zilizofichwa za mwenyeji (`mcpb/manifest.json` `user_config`, `.claude-plugin/plugin.json` `userConfig`, `.cursor-plugin/plugin.json` `variables`) au vigeu vya mazingira vya ndani. Usiwahi kubandika funguo za API, vidakuzi, au OTP kwenye gumzo la LLM.

### Nini hutokea ikiwa kiolezo cha hiari cha `${VAR}` hakijawekwa kwenye MCP?

Violezo ambavyo havijawekwa vinapuuzwa kwa usalama na Beast Search hurejea moja kwa moja kwenye hali isiyojulikana bila funguo.

### Je, `bs` huficha siri na vidakuzi kwenye kumbukumbu za utatuzi?

Ndiyo. Tokeni zote, funguo za API, na vidakuzi hubadilishwa kuwa `[REDACTED]` kwenye kumbukumbu za `Debug`.

### Je, `bs` huwahi kusoma au kubadilisha wasifu wangu wa kivinjari cha kibinafsi?

Hapana. Beast Search haisomi hifadhi za vidakuzi za vivinjari wala kuendesha vivinjari vya kibinafsi.

### Overlays za `sources/` na uingizaji wa OPML 2.0 hupanuaje mipasho?

Beast Search inasaidia **overlays 14 za `sources/`** za kuongeza sajili maalum, mipasho ya RSS, bodi za ajira, na saraka bila kuunda upya binari, pamoja na uingizaji wa **OPML 2.0** katika `bs news`. Tazama [docs/sources.md](../../docs/sources.md).

---

## 3. Hali za MCP, Bajeti za Muktadha na `ErrorEnvelope`

### Kuna tofauti gani kati ya hali za MCP `lean`, `discover`, `full`, na `custom`?

- `--mode lean` *(chaguo-msingi)*: `search` na `fetch` pekee.
- `--mode discover`: `search_tools` na `call_tool` kama meta-router juu ya zana zote **45**.
- `--mode full`: zana zote **45** moja kwa moja (ongeza `--compact-schemas` kubana).
- `--mode custom --tools <orodha>`: zana ulizozichagua pekee.

### Hali ya `discover` hutumia zana na herufi ngapi?

`discover` inaonyesha zana `2` kwa herufi `1,022` za RPC (`941` JSON, `~235` tokeni) — punguzo la **`-96.3%`** dhidi ya `full` (zana `43`, herufi `25,680` za RPC, `~6,400` tokeni). `lean` hutumia zana `2` na herufi `1,033` za RPC (`~247` tokeni).

### Hali ya `discover` huzuiaje msongamano wa zana kwenye Turn 0?

Badala ya kuingiza miundo 43 mikubwa ya JSON kwenye kila mazungumzo, `discover` hutangaza `search_tools` na `call_tool` pekee na huvuta muundo wa zana inapohitajika tu.

### Nitumie lini `bs mcp --mode full --compact-schemas`?

Wakati mteja wako hawezi kutumia meta-router kwa urahisi na anahitaji zana zote 43 kwa nusu ya gharama ya tokeni (herufi `12,952` za RPC, `~3,218` tokeni, **`-49.7%`**).

### Ninawezaje kuwasha zana maalum pekee kwa `--mode custom`?

Tumia `--mode custom --tools search,fetch,docs,pkg,research` kwenye CLI au weka `mcp_mode = "custom"` na `enabled_tools = [...]` ndani ya `config.toml`.

### Ninawezaje kuendesha `bs mcp` kupitia Streamable HTTP na uthibitishaji wa Bearer?

Endesha `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. Inaweka kikomo cha mwili `1 MiB`, kikomo cha kasi (`120` maombi/`60` sekunde), ukaguzi wa `Host`/`Origin`, na uthibitishaji wa Bearer.

### Nini hutokea jibu la MCP likizidi kikomo cha muktadha?

Matokeo makubwa huhifadhiwa kwenye faili ya ndani (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) pamoja na dokezo `[Truncated — Full output saved: <path>]`.

### `ErrorEnvelope` ni nini?

Zana ikishindwa, `bs mcp` hurudisha `isError: true` na `ErrorEnvelope` yenye `code`, `message`, `retryable`, `did_you_mean`, `retry_example`, na `hint` ili ajenti apone kwenye jaribio moja linalofuata.

### `--text-only`, `--max-chars`, `--budget-tokens`, na `--wrap-untrusted` huokoaje tokeni?

Hupunguza maelezo yasiyo ya lazima, hufanya ukataji salama wa UTF-8, na kufunga maandishi ya nje kuzuia mashambulizi ya prompt injection.

---

## 4. Utafutaji wa Wavuti na Upakuaji Unaolindwa

### `bs search` huchanganya injini zipi kwa RRF (`k=60`)?

DuckDuckGo (na Lite), Bing, Yahoo, Startpage, Mojeek, Wikipedia, na `BS_SEARXNG_URL` ya hiari, kisha huunganisha kwa Reciprocal Rank Fusion (`k=60`).

### Usahihi wa utafutaji wa moja kwa moja katika `bs bench --search` ni upi?

Katika toleo la `v0.4.0`, ilipita maswali **`29 / 30` (`96.67%`)** kwa wastani wa `0.7565 s`, p95 `1.3159 s`, na `20.57 MiB` RSS.

### Je, ninaweza kuunganisha SearXNG yangu kupitia `BS_SEARXNG_URL`?

Ndiyo. Weka `BS_SEARXNG_URL=http://127.0.0.1:8888`. Docker haihitajiki.

### `bs fetch` hushughulikiaje alama za TLS/HTTP2 bila Chromium?

Inatumia wasifu wa BoringSSL TLS/HTTP2 (`--preset`) kutoa salamu halisi za kivinjari cha kisasa kutoka kwa Rust bila kumbukumbu kubwa ya Chromium.

### Ni watoa huduma wepi wa ulinzi wa bot waliopita `bs bench --bots`?

`v0.4.0` ilipita tovuti **`44 / 61` (`72.13%`)** (`1.4579 s` med, `5.1848 s` p95, `41.42 MiB` RSS): Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`.

### `bs fetch` hutatuaje Anubis PoW na changamoto nyepesi za JS nje ya mtandao?

Kupitia kitatuzi cha SHA-256 PoW cha Rust (`pow_challenge.rs`) na QuickJS-NG nje ya mtandao (`16 MiB` heap, `256 KiB` stack, muda wa `5 s`).

### `bs crawl` (`redb`) na `bs map` huepukaje kutambaa kupita kiasi?

`redb` ya diski, `AutoThrottle`, na `robots.txt` (RFC 9309) hudhibiti kumbukumbu. `bs map` hutumia `/llms.txt`, `/robots.txt`, na ramani za XML.

### Ulinzi wa SSRF, kufunga DNS, na ukaguzi wa uelekezaji hufanyaje kazi?

Huzuia itifaki zisizo za HTTP(S), `localhost`, na IP za faragha, hufunga IP zilizothibitishwa, na hukagua kila uelekezaji (`MAX_REDIRECTS = 5`).

---

## 5. Utafiti wa Kina na Router ya Hatua 4

`bs research` hufanya utafiti wa hatua 4 bila API ya LLM: (1) uainishaji wa nia (`ResearchIntent`), (2) utafutaji na upakuaji wa vyanzo vingi, (3) kuondoa nakala (MinHash), kupanga (MMR) na upanuzi wa 2-hop, (4) usanisi wenye manukuu `[1]..[N]`. `FreshnessWindow` (`24h..5y`) hurekebisha upya wa vyanzo.

---

## 6. Sidecars za Hiari za AI ya Ndani (`Vision, OCR & Embeddings`)

Binari ya `bs` haina uzani wowote wa modeli. `local_ai.tier` imezimwa (`off`) kwa chaguo-msingi. Zana zote 43 za MCP na mtiririko wote wa msingi hufanya kazi 100% kwa Rust safi bila sidecars za AI.

---

## 7. Usalama wa Ujuzi na Uthibitishaji wa Ugavi

`bs skill-search` hukagua kwa njia tuli (bila kutekeleza msimbo) prompt injection (`PI-001..003`), Unicode smuggling (`UNI-001..004`), wizi wa siri (`EXFIL-001..003`), utekelezaji hatari (`EXEC-001..005`), sumu ya MCP (`MCP-001..004`), typosquatting, na SPDX (`SUP-001..003`). Tumia `--pin` na `--verify-pin` kuzuia mabadiliko ya ghafla. Tazama [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. Ajira na Akili ya Kazi

`bs jobs` huuliza API 10 za ATS kwa waajiri **533** pamoja na mipasho 8 ya kazi za mbali na bodi 109 za kikanda bila funguo za API. Tazama [docs/jobs.md](../../docs/jobs.md).

---

## 9. `Identity Lookup` (`bs hunter` / `bs osint`)

`bs hunter` ina sahihi **480 za majina ya watumiaji** na alama **60 za teknolojia zinazolingana na Wappalyzer**, pamoja na passive CT, uchujaji wa soft-404, favicon hash, IANA RDAP, na TweetFeed v1 IOC. Tazama [docs/hunter.md](../../docs/hunter.md).

---

## 10. `Universities & Scholarships`, `Travel, Visas & Maps`, na `Papers, Books & Patents`

- **`bs academia`**: `uni`, `scholarships` (`.ics`), `tests`, `exchanges`, na `visa` (lango 10 rasmi).
- **`bs visas --country <ISO2>`**: Lango **15 rasmi za serikali** kwa aina **8 za visa**.
- **`bs papers` & `bs books`**: arXiv, OpenAlex, Semantic Scholar, Europe PMC, Open Library, Internet Archive, DOAB, Gutendex (OA halali tu).
- **`bs maps --preset`**: OpenStreetMap Nominatim na Overpass.

---

## 11. `Startups, Investors & Grants`, Ununuzi na Ofa

- **`bs startups --mode`**: `launches`, `funding`, `funded`, `launch`, `sponsors`, `investors`.
- **`bs investors`**: SEC EDGAR `Form D`/`C`/`ADV` (`110 ms` kikomo).
- **`bs sponsors`**: OpenCollective, GitHub Sponsors, JSON-LD, ProPublica 990.
- **`bs free`**: Viwango vya bure na mikopo (`--stack`, `--compare`).
- **`bs shop` & `bs deals`**: Ulinganisho wa bidhaa, Frankfurter FX (`24h` TTL), na uchujaji wa tovuti feki za kuponi.

---

## 12. Habari, `Media, Music & Sound`, na `Events & Communities`

- **`bs news`**: Mipasho **258** ya RSS/Atom kutoka nchi **32**, OPML 2.0, na kalenda ya Forex Factory.
- **`bs media`**: Wikimedia Commons, Openverse, NASA, Internet Archive, Met CC0, Iconify, Poly Haven CC0.
- **`bs music`**: MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata, Openverse Audio.
- **`bs communities`**: Reddit, Discord, Threads, WhatsApp Channels, Facebook Groups, Lemmy, Matrix, Slack.
- **`bs youtube --list-tracks`**: Hupata orodha ya manukuu bila kupakua video.

---

## 13. Mitandao ya Kijamii na Faragha ya BYOK

`bs x`, `bs linkedin`, `bs insta`, `bs facebook`, na `bs tiktok` hutafuta data za umma. `--cookie-file` na `--cdp-url` hazisomi kamwe wasifu wako wa kivinjari cha kibinafsi.

---

## 14. `Git Intelligence`, Nyaraka, Vifurushi, Muundo na Ukaguzi

- **`bs git --arch` / `--advise`**: Ramani ya Personalized PageRank (`alpha=0.85`, `25` mizunguko) na ripoti ya ADR/Mermaid.
- **`bs docs`**: `docs.rs`, MDN, PyPI, npm, Go, RFC, `/llms.txt`, `--diff`, na `--stackoverflow`.
- **`bs pkg`**: Sajili **12**, familia **9** za manifest/lockfile, OSV, SPDX, typosquatting, SBOM.
- **`bs design`**, **`bs ui`** (maktaba `156`), **`bs fonts`** (`113` + `1,700+`), **`bs colors`** (`32 MiB` PNG guard, WCAG/APCA, `--shadcn`).
- **`bs audit`**: Kanuni **125+** za SEO/GEO/AEO, `--keywords`, na `--a11y`.

---

## 15. Faili za Ndani na Utafutaji wa Vipindi vya AI

`bs local` ni **100% ya kusoma tu** na imefungwa kwa chaguo-msingi kwenye MCP (`features.local.enabled = false`). Huzuia `.git`, `.ssh`, `.env*`, na faili za vitambulisho. Inasaidia `--props`, `--list-archive`, `--duplicates`, `--all-drives`, `--scan`, na `--sessions` kwa zana 9 za AI. Tazama [docs/local.md](../../docs/local.md).

---

## 16. Leseni, SDK na Utatuzi

- **Leseni:** **`AGPL-3.0-only`** ([LICENSE](../../LICENSE)); leseni pacha ya kibiashara: [CLA.md](../../CLA.md). Sifa za `CC BY 4.0`: [NOTICE](../../NOTICE).
- **SDK:** Rust (`crates/bs-sdk`), Python (`sdk/python/`), TypeScript (`sdk/ts/`), Go (`sdk/go/`).
- **Usalama:** Crate zote **14** zina `#![forbid(unsafe_code)]`, vitalu `0` vya `unsafe {`, majaribio `918` yamepita / `0` yameshindwa, `0` CVE.
- **Utatuzi:** Endesha `bs config show` na `bs bench --smoke`.

---

## 17. Ulinganisho wa Open-Source

- **Firecrawl:** Cloud API/Docker dhidi ya binari ya `27.774 MiB` ya Rust (`AGPL-3.0-only`).
- **Tavily / Exa / Perplexity:** Huduma zinazohitaji funguo za API dhidi ya RRF (`k=60`) na router ya hatua 4 ya Rust.
- **Crawl4AI / Playwright:** Python/Node + Chromium dhidi ya BoringSSL TLS + QuickJS-NG (`41.42 MiB` RSS).
- **SearXNG:** Docker/Python dhidi ya binari moja + `BS_SEARXNG_URL` ya hiari.
- **Sherlock / Maigret / Findomain:** Zana tofauti dhidi ya `bs hunter` (sahihi `480`, alama `60` za Wappalyzer).
- **DataForSEO / Ahrefs:** Hifadhidata za kulipia dhidi ya `bs audit --keywords` ya bure.
- **Snyk Agent Scan / SkillSpector:** Vichanganuzi vya kibiashara dhidi ya `bs skill-search` (`0..=100`, `--pin`).
