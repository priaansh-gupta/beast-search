# Beast Search (`bs`) v0.5.0: Maswali Yanayoulizwa Mara kwa Mara (FAQ)

Rejea kamili inayoshughulikia maswali yote 500 yanayoulizwa mara kwa mara kuhusu Beast Search (`bs`) v0.5.0 (crate 14 safi za Rust salama, vitendo 53 vya `bs_run` MCP vya kusoma tu, MSRV `1.101`, `AGPL-3.0-only`).

---

## 1. Msingi na Bila Funguo (Zero-Key)

### Beast Search (`bs`) ni nini kwa aya moja?

Beast Search (`bs`) ni zana ya mstari wa amri ya Rust salama, seva ya MCP ya zana 1 (`bs_run`), na SDK ya lugha 4 kwa ajili ya utafutaji wa wavuti, stealth fetching, utoaji uliopangwa, utafiti, masoko, ukaguzi wa usalama, na akili ya faili za ndani. Toleo la `0.5.0` hukusanywa kuwa binari moja inayojitegemea iliyojengwa kwenye MSRV `1.101` (`AGPL-3.0-only`) bila funguo za API za lazima, bila vitegemezi vya Node.js/Python/Docker, na bila kuhitaji kivinjari kisicho na kichwa.

### Kwa nini Beast Search inasisitiza kutokuwa na funguo za API za lazima?

Funguo za API za lazima huleta ugumu wa kujisajili, wasiwasi wa gharama kwa kila ombi, na hatari ya usimamizi wa siri ndani ya ajenti wa AI. Kwa kutegemea vyanzo vya umma vya moja kwa moja, vifurushi vya data wazi vilivyochaguliwa, vichanganuzi vya Rust salama, na injini nyingi za utafutaji za akiba, `bs` hufanya kazi mara tu baada ya kusakinishwa. Ni usomaji wa hiari wa mitandao ya kijamii iliyofungwa pekee unaoweza kufaidika na kipindi cha akaunti ya muda kupitia `bs auth`.

### Je, Beast Search inahitaji Python, Node.js, Deno, Docker, au Chromium?

Hapana. Binari ya `bs` huendeshwa moja kwa moja kwenye Windows, macOS, na Linux bila mifumo ya nje ya uendeshaji, injini za kontena, au usakinishaji wa kivinjari. Vizindua vya lugha kama `npx @priaansh-gupta/beast-search` au `uvx --from beast-search-cli bs` hupakua tu na kuthibitisha SHA-256 ya binari ya Rust iliyojengwa tayari kabla ya kuiendesha.

### Ni crate ngapi zinazounda workspace ya Beast Search `v0.5.0`?

Workspace inajumuisha crate **14** safi za maktaba na binari za Rust salama (`bs-core`, `bs-extract`, `bs-challenge`, `bs-search`, `bs-crawl`, `bs-mcp`, `bs-cli`, `bs-social`, `bs-dev`, `bs-local`, `bs-jobs`, `bs-research`, `bs-osint`, na `bs-sdk`). Crate ya zamani ya `bs-news` iliunganishwa ndani ya `bs-social::news` ili mipasho ya habari, uchanganuzi wa RSS/Atom, na ishara za kijamii vishiriki safu moja ya mtandao na usalama.

### `#![forbid(unsafe_code)]` inamaanisha nini katika workspace yote?

Kila mzizi wa crate ya maktaba na `bs-cli/src/main.rs` hulazimisha `#![forbid(unsafe_code)]` pamoja na kanuni ya workspace `unsafe_code = "forbid"` katika `Cargo.toml`. Dhamana hiyo inayosimamiwa na mkusanyaji huzuia dereference za viashiria ghafi, hitilafu za kumbukumbu za mikono, na vitalu vya FFI visivyodhibitiwa popote ndani ya msimbo chanzo wa Beast Search.

### Ni toleo gani la Rust na edition inayohitajika na `bs` `v0.5.0`?

Beast Search `v0.5.0` hutumia Rust Edition `2024` na huweka `rust-version = "1.101"` (iliyothibitishwa kwenye `rustc 1.101.0`). Inatumia vipengele vya kisasa vya Rust `1.101` kama vile `trim-paths = "object"` katika ujenzi wa toleo, vidokezo vya `#[optimize(size)]` na `#[optimize(speed)]`, umbizo la `Debug` lililofichwa kupitia `field_with`, `String::into_chars`, na `Vec::try_remove`.

### `trim-paths = "object"` inafanya nini katika wasifu wa toleo (release profile)?

Kuweka `trim-paths = "object"` katika `[profile.release]` kunaelekeza Cargo na `rustc` kuondoa njia kamili za faili za ndani kutoka kwenye vitu vya toleo vilivyokusanywa na ujumbe wa panic. Hii inaboresha uwezo wa kurudia ujenzi na inazuia kuvuja kwa majina ya watumiaji wa wasanidi au saraka za workspace ndani ya binari za `bs` zinazosambazwa.

### Je, Beast Search inajumuisha vitegemezi vyovyote vipya vya lazima vya C FFI?

Hapana. Crate safi za Rust hushughulikia mifumo midogo mikuu ya `v0.5.0`: `ruzstd` kwa ufunguaji wa vifurushi, `chacha20poly1305` na `getrandom` kwa hifadhi ya AEAD ya auth, `ed25519-dalek` kwa uthibitishaji wa saini za manifest, `hmac` na `sha2` kwa hashing, `quick-xml` kwa XML/OPML ya mtiririko, `feed-rs` kwa mipasho, `grep-searcher`/`grep-regex` kwa utafutaji wa ndani, `jaq-core` kwa ukataji wa JSON, `dom_smoothie` kwa usafishaji wa usomaji, na `serde-sarif` kwa ripoti za SARIF. Ni minyororo mitatu tu ya zamani ya `zstd-sys` iliyoandikwa katika `deny.toml` inayobaki kwenye grafu ya vitegemezi.

### `static-embed` inafanyaje kazi bila maombi ya API ya wingu?

Ikisakinishwa, `bs` inasaidia rasilimali ya ndani ya ufahirisi wa kisemantiki iliyofungashwa maalum (`static-embed`, takriban `29 MiB` kwenye diski na `~3.7 MiB` ikiwa imebanwa, iliyothibitishwa kwa SHA-256). Inafanya kazi kabisa kwenye CPU yako ya ndani bila maombi yoyote ya embedding kwenda nje na hurejea salama kwenye alama za kihisabati inapofanya kazi nje ya mtandao au bila faili zilizohifadhiwa.

### `compact-extract` inashughulikiaje utoaji wa data uliopangwa?

`compact-extract` huendesha vichanganuzi vya kasi vya Rust salama, ikiwa ni pamoja na `JSON-LD`, hydration blobs, majedwali ya HTML, msongamano wa maandishi ya DOM, na vitoaji vya PDF/markup, bila kupakua modeli yoyote ya neva. Unapata muda wa majibu unaotabirika, matokeo yanayorudiwa, na utendaji safi nje ya mtandao bila kubeba faili kubwa za uzani wa modeli kwenye diski.

### Vifurushi 10 vya data vya Tier-A `ruzstd` ni vipi?

Vifurushi vya Tier-A ni hifadhidata za rejea zenye leseni huria (`CC0-1.0`, `Unlicense`, au `US-Gov-PD`) zilizobanwa na `ruzstd` ya Rust salama na kuthibitishwa dhidi ya SHA-256 katika `sources/pack_manifest.toml`. Kwa pamoja vina jumla ya baiti `636,640` zikiwa zimebanwa, chini sana ya kikomo kikali cha `15 MiB` (baiti `15,728,640`), na hupakia kwa usalama nje ya mtandao na ulinzi dhidi ya mabomu ya ufunguaji.

### Vifurushi vya data vya runtime vya Tier-B vinatofautianaje na vile vya Tier-A?

Vifurushi vya Tier-B huhifadhi orodha kubwa zaidi za jamii au zenye leseni tofauti (kama vile sheria za kusafisha URL, majina marefu ya ATS, au orodha za sheria za majina ya watumiaji ya OSINT) ambazo hazipaswi kuunganishwa ndani ya binari kuu. Badala yake, `bs sources sync` huvipakua inapohitajika kupitia HTTPS kwa ulinzi wa SSRF wa `PinnedResolver`, uthibitishaji wa SHA-256, na urejeshaji safi wa `--offline`.

### Overlays na vyanzo maalum vya BYO ni nini katika Beast Search?

Overlays ni faili za usanidi za TOML zilizo chini ya `sources/` (kwa mfano `finance.toml`, `legal.toml`, `safety.toml`, `leads.toml`, `markets.toml`, `trade.toml`, `ats.toml`, `feeds.toml`, `threat_feeds.toml`, `privacy_grades.toml`, na `startup-directories.toml`) zinazoeleza vyanzo vya umma na vidokezo vya uchakataji. Unaweza pia kuongeza vyanzo vyako maalum (BYO custom sources) pamoja na vitambulisho vya hiari vilivyohifadhiwa kupitia `bs auth` chini ya `source:<id>`, bila kuandika URL ndani ya msimbo au kuvujisha siri.

### Kwa nini `AGENTS.md` inatumika badala ya faili za maelekezo maalum kwa kila mwenyeji?

Beast Search inabaki kuwa huru kutoka kwa zana maalum ili ifanye kazi sawa katika wenyeji wote 12 wa MCP wanaosaidiwa. Kuweka mwongozo rasmi wa ajenti katika `AGENTS.md` na `rules/beast-search.md` huepuka kudumisha faili za sheria zinazotofautiana kwa kila IDE.

### Ni mapishi mangapi ya mtiririko wa kazi yanayokuja pamoja katika `recipes/`?

Mapishi kumi ya mtiririko wa kazi wa JSON yaliyo tayari kuendeshwa yanapatikana katika `recipes/`: `consumer-vet-company.json`, `event-planner.json`, `expat-city-brief.json`, `founder-launch-scan.json`, `last30days-pulse.json`, `paper-code-audit.json`, `parent-recall-check.json`, `security-advisory-brief.json`, `storm-brief.json`, na `travel-brief.json`. Kila kichocheo huunganisha hatua halisi za `bs` kuwa muhtasari unaorudiwa wa hatua nyingi unaoweza kubinafsisha au kukagua.

### Kuna miongozo mingapi ndani ya `docs/`?

Hazina inajumuisha miongozo **68** ya Markdown iliyoorodheshwa kutoka [docs/README.md](../../docs/README.md). Inashughulikia utafutaji mkuu wa wavuti na upakuaji, zana za uundaji/usalama/muundo, mtiririko wa data/masoko/biashara/ugunduzi, utafutaji wa faili za ndani, matumizi ya MCP ya zana 1 `bs_run`, `auth`, `analytics`, `hooks`, `runtime`, `monitoring`, na SDK zote 4.

### Ni majaribio mangapi ya kiotomatiki yanayothibitisha `v0.5.0`?

Beast Search `v0.5.0` imethibitishwa na majaribio **5,099** ya Rust (pamoja na majaribio **53** ya nyaraka) na majaribio **71** ya SDK za Go/Python/TypeScript, jumla ya majaribio **5,170** ya kiotomatiki yenye makosa `0` na majaribio `0` yaliyopuuzwa. Yanajumuisha majaribio ya vitengo, matriki ya mkataba ya vitendo 53 vya `bs_run`, ukaguzi wa CLI wa `assert_cmd`, sindano ya hitilafu za HTTP ya `wiremock`, majaribio ya sifa ya `proptest`, na picha za `insta`.

### Njia ya haraka zaidi ya kuthibitisha usakinishaji wangu wa `bs` unafanya kazi nje ya mtandao ni ipi?

Endesha `bs --version` kisha `bs status --json`. Amri zote mbili hufanya kazi nje ya mtandao kabisa bila maombi ya mtandao, zikirudisha toleo la binari, njia rasmi za data/kache, hali ya rasilimali za runtime, afya ya vifurushi, na hali ya hifadhi ya `redb` katika JSON safi.

### `bs` inafanyaje kazi wakati `BS_OFFLINE=1` imewekwa?

Kuweka `BS_OFFLINE=1` kunaiambia Beast Search na kichukuaji chake cha runtime kuruka upakuaji wa nje na ukaguzi wa masasisho ya mbali. Vitendo vinavyoweza kufanya kazi nje ya mtandao, kama `status`, `help`, `local`, `git`, `fonts`, `colors`, `apis`, `free`, ukaguzi wa `design`, na usomaji wa `PageCache`, vinaendelea kufanya kazi huku amri zinazohitaji mtandao zikirudisha bahasha safi za makosa ya nje ya mtandao badala ya kukwama.

### `bs config` inadhibiti nini?

`bs config` inasimamia mapendeleo ya kudumu ya ndani kama vile kufunga mwongozo wa kwanza (`first_run_seen`), vizingiti vya vikumbusho vya vipindi (`remind_after_sessions`), na chaguo-msingi za sera. Inahifadhi mipangilio chini ya saraka moja rasmi ya usanidi ya OS iliyoamuliwa na `bs-core::paths` ili CLI, MCP, na kisakinishi vikubaliane mahali hali inapoishi.

### Je, Beast Search ni mbadala wa kivinjari kamili kisicho na kichwa?

Hapana. `bs` ni bora kwa upakuaji wa haraka wa HTTP/TLS, utoaji uliopangwa, utafutaji wa injini nyingi, na utafutaji wa API zilizochaguliwa kwa sehemu ndogo ya kumbukumbu ya Chromium. Kwa programu za SPA zinazoingiliana sana zinazohitaji mibofyo halisi ya DOM, uingiaji wa kuona wa hatua nyingi, au picha za skrini, unganisha `bs` na zana maalum ya kivinjari.

### Beast Search hupangaje matokeo ya mashine kwa ajili ya hati na ajenti?

Weka `--json` (au `--json=true`) ili kutoa JSON inayosomeka na mashine kwenye `stdout`, huku maonyo na uchunguzi vikibaki kwenye `stderr`. Uchanganuzi wa chaguo husimama kwenye `--`, kuhakikisha maswali halisi yanayoanza na kistari yanachukuliwa kama ingizo la mtumiaji badala ya bendera za CLI.

### Nini hutokea mtumiaji anapoweka amri ndogo isiyojulikana au kosa la tahajia?

Beast Search hunasa hitilafu za hoja za Clap na runtime na kutoa `ErrorEnvelope` iliyopangwa yenye `code`, `message`, `retryable`, `did_you_mean`, `retry_example`, na `hint`. Wanadamu na ajenti wa AI wanaweza kujirekebisha mara moja bila kubahatisha sintaksia ya bendera kutoka kwenye ujumbe ghafi wa hitilafu.

### Je, `bs` hutuma telemetry yoyote kwa mdumishaji?

Hapana. Beast Search haina telemetry ya kurudi nyumbani, haina ripoti za hitilafu za kiotomatiki, na haina upakiaji wa uchambuzi wa chinichini. Vipimo vya matumizi vya hiari vinavyoombwa kupitia `bs analytics` huhifadhiwa ndani kabisa katika `redb` kwa chumvi za kila siku zinazozungushwa na CSPRNG na muda wa kuhifadhi wa siku 90.

### Kwa nini `FEATURES.md`, `BENCHMARKS.md`, na `llms-full.txt` zinadumishwa pamoja na `README.md`?

Wasomaji tofauti wanahitaji sehemu tofauti za kuanzia: [README.md](../../README.md) hutoa muhtasari mfupi na amri za usakinishaji, [FEATURES.md](../../FEATURES.md) hutoa muhtasari wa mtiririko wote wa kazi kwa mistari mifupi, [BENCHMARKS.md](../../BENCHMARKS.md) huweka vipimo vinavyorudiwa kutoka `benchmarks/v0.5.0.json`, na [llms-full.txt](../../llms-full.txt) hufungasha muktadha safi kwa ufahirisi wa LLM na utafutaji wa nyaraka.

### Je, kuna amri au vifuniko vya zamani vya AI kwenye kifaa vilivyobaki katika `v0.5.0`?

Moduli ya zamani ya usaidizi kwenye kifaa na vifuniko vya zamani vya SDK kutoka matoleo ya awali viliondolewa katika `v0.5.0`. Ikiwa usanidi wa zamani au hati bado inarejelea mipangilio hiyo iliyoondolewa, `bs` hutoa onyo la wazi na kuipuuza badala ya kushindwa kuanza.

### Je, Beast Search inafanya utambuzi wa maandishi kutoka picha (OCR) au uchambuzi wa picha?

Hapana. Beast Search haijumuishi injini za OCR au modeli za uelewa wa picha. Kwa PDF, `bs extract` hutumia utoaji wa maandishi na mpangilio wa Rust salama (ikishughulikia safu za maandishi za `ToUnicode`/CMap kwa usafi) na inaripoti wakati PDF inaonekana kuwa imeskaniwa ili uipeleke kwenye zana maalum.

### Beast Search inawezaje kuweka ukubwa wa binari kuwa wa wastani huku ikisaidia mtiririko wa kazi 40+?

Wasifu wa toleo huwasha `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, na `trim-paths = "object"`. Msaada baridi wa CLI, wajenzi wa orodha tuli, na viumbaji vya schema pia hubeba vidokezo vya `#[optimize(size)]` ili maandishi yanayotumiwa mara chache yasijaze kache za maelekezo moto.

### Kuna tofauti gani kati ya amri za CLI za `bs` na vitendo vya MCP vya `bs_run`?

Zote mbili hutoa crate zilezile za kikoa za Rust salama (`bs-search`, `bs-extract`, `bs-dev`, `bs-jobs`, `bs-osint`, `bs-social`, `bs-local`, `bs-research`, `bs-crawl`). CLI hutoa amri ndogo rahisi, bendera, na umbizo la terminal kwa wanadamu na hati za shell, huku `bs mcp` ikitoa zana moja ya `bs_run` yenye vitendo **53** rasmi vya kusoma tu vilivyoboreshwa kwa bajeti za tokeni za LLM.

### Je, Beast Search inaweza kufanya kazi ndani ya mfumo wa faili wa kusoma tu?

Ndiyo. Amri rasmi ya Docker huendeshwa na `--read-only --cap-drop ALL --memory 64m` kwa vipindi vya stdio MCP. Vitendo vya kusoma tu na `bs status --json` havijaribu kamwe kuunda faili za SQLite/`redb` wakati njia ya hifadhidata haipo kwenye diski.

### `bs` inalindaje dhidi ya prompt injection kutoka kurasa za wavuti zilizopakuliwa?

Wakati `wrap_untrusted` imewashwa (pendekezo chaguo-msingi kwa ajenti), maandishi ya nje yaliyopakuliwa na kutafutwa huwekwa ndani ya alama za mipaka za maudhui yasiyoaminika kupitia `delimit_untrusted`. Hii inasaidia ajenti wa AI kutofautisha kati ya data tuli zilizopatikana na maelekezo ya mfumo au mtumiaji yanayoaminika.

### Umuhimu wa `bs markets` (`#53`) katika `v0.5.0` ni upi?

`markets` ni kitendo cha 53 rasmi kilichoongezwa katika `v0.5.0`, kinachotoa utafutaji wa kusoma tu wa uchumi mkuu wa dunia, benki kuu, biashara, nyaraka za SEC, crypto/DeFi, na orodha za vikwazo katika nchi nyingi. Kinarudisha data ya umma iliyopangwa pamoja na kanusho la lazima la taarifa linalowakumbusha watumiaji kuwa matokeo si ushauri wa kifedha.

### Je, ninaweza kupachika crate za Beast Search moja kwa moja ndani ya programu yangu ya Rust?

Ndiyo. Workspace inatoa crate safi za maktaba na crate yenye aina ya `bs-sdk` (`0.5.0`) pamoja na wajenzi, ndoano, na wasaidizi salama wa webhook wa SSRF. Kwa sababu leseni ya workspace ni `AGPL-3.0-only`, thibitisha wajibu wako wa usambazaji kabla ya kusambaza binari zinazotokana au huduma za mtandao zinazopangishwa.

### Ninawezaje kukagua ikiwa kipengele ni salama kutumia katika bomba la CI la kiotomatiki?

Tafuta bendera za nje ya mtandao/kusoma tu (`--offline`, `--json`, `--quiet`, `--no-color`) na ukague `bs status --json` kwanza. Amri zote za CLI hurudisha misimbo ya kutoka inayotabirika inayolingana na uwanja wa JSON `exit_code`, na `bs audit --format sarif` hutoa JSON ya kawaida ya SARIF inayofaa kwa dashibodi za usalama za CI.

### Ninaweza kupata wapi tafsiri za README, nyaraka, na FAQ?

Beast Search inadumisha nyaraka zilizosawazishwa katika lugha **19** ndani ya `i18n/` (`ar`, `bn`, `de`, `es`, `fr`, `hi`, `id`, `it`, `ja`, `ko`, `pl`, `pt-BR`, `ru`, `sw`, `ta`, `tr`, `ur`, `vi`, na `zh-CN`). Kila saraka ya lugha huakisi nyaraka kuu, `README.md`, na muundo wa maswali 500 wa `FAQ.md`.

## 2. Usakinishaji, TUI, Wenyeji 12 na Ndoano (Hooks)

### Njia ya haraka zaidi ya kusakinisha Beast Search kwenye kompyuta yenye Node.js ni ipi?

Endesha `npx @priaansh-gupta/beast-search` (au `npm install -g @priaansh-gupta/beast-search && bs install`) kwenye Node.js 18 au mpya zaidi. Kizindua cha npm hupakua kumbukumbu ya toleo inayolingana na jukwaa lako, hukagua hakikisho lake la SHA-256, na kuzindua usanidi shirikishi wa `bs install` bila kuhitaji Rust kusakinishwa.

### Ninawezaje kusakinisha Beast Search kwa Homebrew kwenye macOS au Linux?

Endesha `brew install priaansh-gupta/search/beast-search`. Homebrew huweka `bs` moja kwa moja kwenye `PATH` yako na kufuatilia hakikisho la SHA-256 la kumbukumbu ya toleo lililotangazwa katika formula ili masasisho yabaki yanayorudiwa kwa `brew upgrade beast-search`.

### Ninawezaje kusakinisha Beast Search kwenye Windows kwa Scoop?

Endesha `scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search`. Scoop husimamia faili moja ya `bs.exe` kwa usafi ndani ya wasifu wako wa mtumiaji bila kuhitaji ruhusa za Msimamizi au kubadilisha saraka za mfumo.

### Ninawezaje kusakinisha Beast Search kwa kutumia Cargo Binstall?

Ikiwa tayari unatumia zana za Rust, endesha `cargo binstall bs-cli` kuchukua binari ya toleo iliyojengwa tayari kwa lengo lako. Hii huepuka kukusanya workspace nzima ya crate 14 na vitegemezi vya BoringSSL/TLS kutoka mwanzo.

### Ninawezaje kusakinisha Beast Search kwa Python (`uvx` au `pip`)?

Endesha `uvx --from beast-search-cli bs --version` kuita kizindua kilichothibitishwa cha binari bila kusakinisha Node.js au Rust. Unaweza pia kusakinisha SDK tofauti ya Python (`pip install beast-search`) unapotaka vifuniko vya programu za Python karibu na CLI ya ndani ya `bs`.

### Ninawezaje kuendesha Beast Search kupitia Docker?

Tekeleza `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` kwa seva ngumu ya stdio MCP. Kontena huondoa uwezo wote wa Linux, hulazimisha mfumo wa faili wa kusoma tu, na huendeshwa kwa urahisi ndani ya kikomo cha kumbukumbu cha 64 MiB.

### Ninawezaje kujenga Beast Search kutoka msimbo chanzo?

Sakinisha Rust `1.101.0` au mpya zaidi (pamoja na CMake, NASM, na zana zako za C za jukwaa kwa kitegemezi cha zamani cha TLS), kisha endesha `cargo build --release -p bs-cli --locked`. Binari iliyokusanywa huwekwa kwenye `target/release/bs` (au `target\release\bs.exe` kwenye Windows) ikiwa na fat LTO na `trim-paths = "object"`.

### Je, binari za toleo zilizojengwa tayari zinathibitishwa kwa SHA-256 wakati wa usakinishaji?

Ndiyo. Kizindua cha npm (`@priaansh-gupta/beast-search`), kizindua cha Python CLI (`beast-search-cli`), formula ya Homebrew, manifest ya Scoop, manifest ya Winget, na `PKGBUILD` ya AUR zote zinafunga SHA-256 dhidi ya vizalia rasmi vya toleo. Upakuaji wa runtime ndani ya `bs update` na `bs sources sync` pia hulazimisha ukaguzi mkali wa SHA-256 kabla ya kubadilisha faili.

### Ni wenyeji na IDE gani 12 za AI zinazosaidiwa na `bs install`?

`bs install` hutambua na kusanidi wenyeji **12** maarufu wa kuandika msimbo wa AI na IDE, ikiwa ni pamoja na `antigravity`, `cursor`, `codex`, `vscode`, `windsurf`, `cline`, `zed`, na `opencode`, pamoja na wateja wakuu wa CLI na desktop wanaotumia itifaki ya MCP. Kila mwenyeji hupokea muundo wa usanidi unaotarajiwa pekee bila kubadilisha au kufuta seva zako nyingine za MCP.

### Ninawezaje kuona mapema kile `bs install` itabadilisha kabla ya kuandika faili yoyote?

Endesha `bs install --dry-run` (kwa hiari pamoja na `--client <host>`). Hali ya dry-run huchapisha kila njia ya faili ya usanidi na mabadiliko yanayopendekezwa bila kugusa mfumo wako wa faili ili uweze kukagua mabadiliko kabla ya kuthibitisha.

### Ninawezaje kusakinisha Beast Search ndani ya Google Antigravity?

Endesha `bs install --client antigravity`. Kisakinishi husajili usanidi wa seva ya MCP ya `bs_run` na kunakili ujuzi uliounganishwa na rasilimali za sheria katika mpangilio wa programu-jalizi wa Antigravity unaotarajiwa ili `bs` ipatikane mara moja katika vipindi vyote.

### Ninawezaje kusakinisha Beast Search kwenye mwenyeji wa CLI wa programu-jalizi za soko?

Tumia amri za soko `/plugin marketplace add priaansh-gupta/beast-search` ikifuatiwa na `/plugin install beast-search@beast-search`, au endesha `bs install --client` kwa jina la mteja husika. Manifest ya programu-jalizi huunganisha seva ya MCP ya `bs_run`, ujuzi uliounganishwa, sheria, na ndoano zinazofunguka salama.

### Ninawezaje kusanidi Beast Search kwa mwenyeji wa desktop MCP?

Endesha `bs install --client` pamoja na kitambulisho cha mteja wa desktop husika. Inasasisha usanidi wa seva ya MCP ya JSON kwa usalama kwa uandishi wa atomiki na kuacha seva zozote zilizopo bila kuguswa.

### Ninawezaje kuunganisha Beast Search na Cursor?

Endesha `bs install --client cursor`. Hiyo husakinisha ingizo la seva ya MCP pamoja na `.cursor-plugin/plugin.json` na `.cursor/rules/beast-search.mdc` ili ajenti wa Cursor wagundue `bs_run` na kufuata chaguo-msingi zake za bajeti ya tokeni kiotomatiki.

### Ninawezaje kuunganisha Beast Search na mwenyeji wa `codex` CLI?

Endesha `bs install --client codex`. Inasajili manifest ya `.codex-plugin/plugin.json` na amri ya MCP ya `bs_run` kwa kutumia muundo wa usanidi unaotarajiwa na Codex CLI.

### Ninawezaje kuunganisha Beast Search na mwenyeji wa CLI wa Google?

Endesha `bs install --client` kwa kitambulisho cha mteja wa CLI wa Google. Inasanidi faili ya kiendelezi na kuunganisha seva ya stdio ya `bs_run` ili mwenyeji aweze kuita vitendo vyote 53 rasmi vya kusoma tu.

### Ninawezaje kuunganisha Beast Search na VS Code, OpenCode, Windsurf, Cline, au Zed?

Endesha `bs install --client vscode` (au `opencode`, `windsurf`, `cline`, au `zed`), au zindua `bs install` bila bendera kuchagua wenyeji wengi kwa maingiliano katika TUI. Kila adapta ya mteja huandika schema kamili inayotarajiwa na kihariri hicho kwa seva za stdio MCP.

### TUI shirikishi ya mtindo wa Clack hufanyaje kazi wakati rangi zimezimwa?

Wakati `NO_COLOR` imewekwa au `TERM=dumb`, Rusty TUI hubadilika kiotomatiki kuwa vidokezo safi vya ASCII bila misimbo ya ANSI. Pia inakataa kupanua `allow_local_roots` bila ruhusa ya wazi, ufikiaji wa faili za ndani hubaki umefungwa hadi utakapokubali wazi.

### Je, `bs install` huwahi kufuta seva zangu za MCP zilizopo?

Hapana. Kisakinishi huchanganua usanidi uliopo wa kila mteja, huunganisha ingizo la `beast-search` pekee, na huhifadhi ufafanuzi wa seva nyingine za MCP, maoni pale inapowezekana, na vigezo vingine vya mazingira.

### Ninawezaje kuondoa Beast Search kwa usafi kutoka kwenye IDE zote zilizosanidiwa?

Endesha `bs uninstall`. Inabadilisha tu maingizo yaliyoundwa na `bs install`, ikiacha seva nyingine za MCP na mipangilio isiyohusiana ya IDE bila kuguswa.

### Je, `bs install` inaweza kuendeshwa bila maingiliano katika CI au hati za dotfiles?

Ndiyo. Kupitisha `--client <name>` (au bendera za wazi kama `--dry-run`) huepuka kukwama kwenye vidokezo shirikishi vya terminal ili uweze kutengeneza usanidi wa kiotomatiki katika kompyuta mpya za wasanidi au devcontainers.

### Mpangilio wa ujuzi uliounganishwa chini ya `skills/beast-search/` ni upi?

Badala ya kusambaza folda 31 tofauti za ujuzi kwenye madirisha ya muktadha ya ajenti, `v0.5.0` hutoa ujuzi **1** uliounganishwa (`skills/beast-search/SKILL.md`) pamoja na miongozo **7** ya rejea inayopakiwa inapohitajika chini ya `skills/beast-search/references/`: `academia-security.md`, `auth-safety.md`, `business-life.md`, `dev-design-audit.md`, `local-analytics.md`, `research-web.md`, na `social-media-news.md`. Hiyo huweka matumizi ya tokeni kuwa madogo huku ikihifadhi mwongozo wa kina kwa kila kikoa.

### Kwa nini kuna faili 7 za rejea za uvivu badala ya `SKILL.md` moja kubwa?

Kupakia kila bendera ya kikoa na mfano wakati wa kuanza kipindi hupoteza maelfu ya tokeni za muktadha katika kila zamu. Kugawanya mwongozo wa kina katika faili 7 zilizolengwa kunamruhusu ajenti kusoma faili pekee inayohusiana na ombi la sasa la mtumiaji (kama `research-web.md` au `dev-design-audit.md`).

### Madhumuni ya `hooks/hooks.json` na `bs hook` ni yapi?

`hooks/hooks.json` hutangaza ndoano nyepesi za mzunguko wa maisha zinazoita `bs hook` badala ya hati tete za `node -e`. Inasoma JSON kwenye `stdin` na kuandika JSON kwenye `stdout` ili vihariri vipokee vidokezo thabiti vya kuanza kipindi bila Node.js na bila kupunguza kasi ya kufungua IDE.

### Nini hutokea ikiwa `bs hook` itashindwa, itapita muda, au haitaweza kupata binari?

`bs hook` imeundwa kufunguka salama (fail open): inatoka kwa `0` na kutoa `{}` ili binari inayokosekana, mazingira yenye vikwazo, au data isiyotarajiwa isiwahi kuzuia au kuharibu kipindi chako cha uandishi wa msimbo. Pia hutambua `CI=1` na kukaa kimya katika mabomba ya kiotomatiki.

### `bs hook` ina kasi gani kwenye Linux, macOS, na Windows?

`bs hook` imeundwa kukaa chini ya `50 ms` kwenye Linux/macOS na chini ya `200 ms` kwenye Windows. Kwa sababu huendeshwa moja kwa moja kama amri ndogo ya Rust bila kuanzisha VM ya Node.js, inaongeza ucheleweshaji mdogo sana kwenye ndoano za IDE.

### Je, `bs hook` inafanya kazi wakati njia ya binari ina nafasi kwenye Windows?

Ndiyo. Ushughulikiaji wa ndoano za Windows hunukuu njia ipasavyo na hutumia maboresho ya Rust `1.101` `CommandExt::inherit_handles` na `ExitCodeExt` ili njia chini ya `C:\Program Files\` au folda za watumiaji zenye nafasi ziendeshwe kwa uhakika bila makosa ya kugawanya shell.

### Kwa nini faili ya zamani ya `hooks.json` iliondolewa katika `v0.5.0`?

Matoleo ya awali yalidumisha faili mbili za ndoano zinazokinzana na schema tofauti za JSON. Kuunganisha kwenye `hooks/hooks.json` inayoungwa mkono na `bs hook` huondoa upotovu wa schema katika programu-jalizi na huondoa hitaji la hati za mstari mmoja za JavaScript.

### `server.json` katika mzizi wa hazina ni nini?

`server.json` ni manifest ya metadata ya Usajili wa MCP inayoelezea seva ya `bs_run` ya Beast Search, toleo (`0.5.0`), URL ya hazina, na maelezo mafupi (`<= 100` herufi). Ukaguzi wa kiotomatiki unathibitisha kuwa toleo lake linasawazishwa na `Cargo.toml` na manifest za programu-jalizi.

### `mcpb/manifest.json` ni nini?

`mcpb/manifest.json` hufungasha Beast Search kama MCP Bundle (`.mcpb`) inayotoa zana moja ya `bs_run`. Inaruhusu wateja wa desktop wanaotambua MCP bundles kukagua metadata, uoanifu wa toleo, na hoja za uzinduzi bila kuhariri JSON kwa mkono.

### Je, `bs install` huwasha kitendo cha mfumo wa faili wa `local` kiotomatiki?

Hapana. Kwa chaguo-msingi, `allow_local_roots` huandikwa kama safu tupu (`[]`), ikifunga kila kitendo cha MCP cha njia ya ndani hadi utakapoweka wazi saraka zinazoruhusiwa. Hii inamzuia ajenti mpya wa AI kusoma faili zisizotarajiwa kwenye diski yako.

### Ninawezaje kupitisha saraka zinazoruhusiwa kwa vitendo vya MCP vya njia ya ndani vya `bs`?

Sanidi `allow_local_roots` waziwazi katika hoja zako za seva ya MCP au usanidi wa mwenyeji na saraka halisi za ndani unazotaka ajenti akague (kwa mfano workspace yako ya mradi). Njia nyeti za mfumo na faili za vitambulisho hubaki zimezuiwa hata ndani ya mizizi inayoruhusiwa.

### `bs update` huboreshaje binari kwa usalama?

`bs update` hukagua manifest ya toleo jipya zaidi, huthibitisha SHA-256 ya kumbukumbu iliyopakuliwa (na saini iliyotengwa pale inapohitajika), na hufanya ubadilishaji wa atomiki wa faili inayotekelezeka. Ikiwa `BS_OFFLINE=1` au `--quiet` inatumika, hunyamazisha mazungumzo au kuruka ukaguzi wa mtandao kwa usafi.

### Ninawezaje kuthibitisha na kusawazisha vifurushi vya data vya Tier-A/Tier-B baada ya kusakinisha?

Endesha `bs sources verify` kukagua uadilifu wa vifurushi vya ndani, SHA-256, na metadata ya leseni nje ya mtandao, au `bs sources sync` kuchukua vifurushi vipya vya runtime vya Tier-B kupitia HTTPS. Ikiwa uko nje ya mtandao, `bs sources sync --offline` huhifadhi kache zilizothibitishwa bila kutoa makosa makubwa.

### Beast Search huhifadhi wapi data zake, kache, na faili za usanidi?

`bs-core::paths` huamua saraka moja rasmi inayofaa kwa OS katika CLI, MCP, na kisakinishi, ikitumia `%LOCALAPPDATA%`/`%APPDATA%` kwenye Windows, `~/Library/Application Support` na `~/Library/Caches` kwenye macOS, na `$XDG_DATA_HOME`/`$XDG_CACHE_HOME`/`$XDG_CONFIG_HOME` kwenye Linux. Kuunganisha njia zote nne za zamani huzuia kache zilizogawanyika na matokeo yasiyolingana ya `status --json`.

### Je, ninaweza kubadilisha mahali Beast Search inapohifadhi kache au data zake kwenye diski?

Ndiyo, vigezo vya kawaida vya mazingira vya XDG/OS vinavyoheshimiwa na `bs-core::paths` vinakuruhusu kuhamisha kache au kutenga majaribio ya muda ya CI bila kuchafua wasifu wako mkuu wa mtumiaji.

### Ninawezaje kuthibitisha toleo la `bs` lililosakinishwa linalingana na seva ya MCP inayozinduliwa na IDE yangu?

Endesha `bs --version` kwenye terminal yako na uilinganishe na `version` iliyoripotiwa ndani ya `bs status --json` au kikaguzi cha MCP cha IDE yako. Ikiwa una nakala nyingi kwenye `PATH` (kwa mfano Scoop na Cargo zote mbili), `which bs` (Linux/macOS) au `Get-Command bs` (PowerShell) huonyesha binari ipi inatangulia.

### Nifanye nini ikiwa programu yangu ya kuzuia virusi itaashiria binari mpya ya Rust kwenye Windows?

Windows Defender mara chache hufanya ukaguzi wa heuristic kwenye binari mpya zisizo na saini ndani ya `target/` au `.tmp/`. Kuongeza ubaguzi wa ndani kwa saraka yako ya uundaji ya `target/` huepuka ucheleweshaji wa I/O wakati wa ujenzi; binari rasmi za toleo huja kila wakati na hakikisho za SHA-256 zinazorudiwa.

### Je, `bs install` inasaidia kusasisha usanidi wa mwenyeji ambao tayari umesakinishwa?

Ndiyo. Kuendesha tena `bs install --client <host>` husasisha kizuizi kilichopo cha `beast-search` kwa njia ya idempotent na njia ya sasa ya binari na chaguo-msingi za `v0.5.0` bila kurudia maingizo.

### Je, `bs` inasakinisha ukamilishaji wa shell (shell completions)?

Ndiyo, CLI hutoa chaguo za kawaida za kuzalisha ukamilishaji ili watumiaji wa Bash, Zsh, Fish, na PowerShell waweze kukamilisha amri ndogo na bendera kwa kichupo moja kwa moja kwenye terminal yao.

### Kwa nini `bs install` haikubali tena bendera za MCP `--mode` au `--tools`?

Katika `v0.5.0`, seva ya MCP hutoa zana moja tu iliyounganishwa ya `bs_run` badala ya kuwaomba watumiaji kuchagua kati ya njia nyingi zinazochanganya za kuonyesha zana. Kuzuia ni vitendo gani ajenti anaweza kuita, weka `BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`, au `BS_DENY_ACTIONS` katika mazingira ya seva.

### Je, bendera za `--mode` za kiwango cha kikoa kama `extract --mode structured` bado zinasaidiwa?

Ndiyo. Ni bendera ya zamani ya `--mode` ya ufichuzi wa seva ya MCP pekee iliyoondolewa. Bendera maalum za kikoa kama `bs extract --mode structured` au `bs prospects --mode ...` zinabaki hai na hazijabadilishwa.

### Ninawezaje kuendesha `bs mcp` katika hali ya Streamable HTTP badala ya stdio?

Zindua `bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"`. Kufunga kwenye loopback (`127.0.0.1`) na tokeni ya bearer iliyo wazi huzuia kuweka seva yako ya utafutaji ya ndani wazi bila uthibitishaji kwenye mtandao wa LAN.

### Je, madirisha mengi ya IDE yanaweza kuunganishwa kwenye `bs mcp` kupitia stdio kwa wakati mmoja?

Ndiyo. Kila dirisha la IDE kwa kawaida huzindua mchakato wake mwepesi wa stdio wa `bs mcp` (`~11–12 MiB` RSS ikiwa imepumzika). Hifadhi ya `redb` na safu ya spooling hushughulikia ufikiaji wa wakati mmoja kati ya michakato kwa usalama bila kuharibu uchambuzi au hali ya kache.

### Nini hutokea ikiwa `bs` itasakinishwa kupitia `npm` kwenye jukwaa lisilo na binari iliyojengwa tayari?

Kizindua cha npm hutambua mifumo ya OS/usanifu isiyosaidiwa kwa usafi, huchapisha kosa la taarifa linaloelekeza kwa `cargo install` au kujenga kutoka chanzo na Rust `1.101+`, na hutoka bila sifuri badala ya kusakinisha kizibo kilichovunjika kimyakimya.

### Je, Beast Search inahitaji ruhusa za msimamizi au `sudo` ili kusakinishwa?

Hapana. Viambishi awali vya watumiaji wa npm, Homebrew (Apple Silicon), Scoop, `cargo binstall`, `uvx`, na `bs install` vyote hufanya kazi ndani ya saraka zinazoweza kuandikwa na mtumiaji.

### Ninawezaje kukagua manifest kamili ya JSON inayosomwa na wenyeji wa programu-jalizi?

Kagua faili za manifest za programu-jalizi moja kwa moja katika mzizi wa hazina (kama vile `plugin.json` na manifest za `.cursor-plugin/`, `.codex-plugin/`). Manifest zote zimefungwa kwa toleo la `0.5.0` na `the manifest sync check`.

### Kwa nini `bs install` hukagua `bs status --json` au uoanifu wa toleo baada ya usanidi?

Kuthibitisha binari inatekelezwa kwa usafi mara tu baada ya usakinishaji hugundua maingizo ya `PATH` yanayokosekana, matatizo ya ruhusa, au njia zisizolingana za faili inayotekelezeka kabla hujarudi kwenye kihariri chako.

### Je, ninaweza kuweka `bs_run` ya Beast Search ikiwa imesakinishwa kwenye IDE moja huku nikiiweka mbali na nyingine?

Ndiyo. Tumia `bs uninstall --client <host>` kuondoa usajili wa mteja huyo mahususi pekee bila kugusa IDE nyingine zilizosanidiwa kwenye kompyuta ileile.

### Je, TUI inasaidia kuchagua wenyeji wengi kwa mara moja?

Ndiyo. Kuendesha `bs install` kwa maingiliano hufungua orodha ya mtindo wa Clack ya uchaguzi mwingi inayoonyesha wenyeji waliotambuliwa kwenye kompyuta yako ili uweze kubadilisha vihariri kadhaa kwa mkupuo mmoja.

### Ninawezaje kusasisha kutoka usakinishaji wa toleo la awali kwenda `v0.5.0`?

Sasisha binari kupitia kidhibiti chako cha vifurushi au `bs update`, kisha endesha tena `bs install` kuhamia kutoka usanidi wa zamani wa MCP wa zana nyingi na ndoano za zamani za `node -e` hadi seva iliyounganishwa ya `bs_run` na binari ya `bs hook`. Angalia [UPGRADING.md](../../UPGRADING.md) kwa orodha kamili ya bendera za zamani zilizoondolewa.

### Nini hutokea kwa maingizo ya zamani ya `hooks.json` baada ya kusasisha?

Kuendesha tena `bs install` hubadilisha usajili wa zamani wa ndoano na ufafanuzi mpya wa `hooks/hooks.json` unaoelekeza moja kwa moja kwenye `bs hook`. Huhitaji tena Node.js kusakinishwa ili tu kuendesha ndoano za kuanza kipindi.

### Je, `bs` inasaidia ujenzi tuli wa Linux `musl` bila `libdbus-1-dev`?

Ndiyo. Ujumuishaji wa keyring hutumia `keyring` v4 za asili bila kuvuta vitegemezi vya C vya `sync-secret-service` / `libdbus-1-dev` kwenye `x86_64-unknown-linux-musl`. Ikiwa hakuna hifadhi ya OS keyring inayopatikana wakati wa utekelezaji, `bs auth` inafungwa salama na `KEYRING_UNAVAILABLE`.

### Ninawezaje kujaribu kwamba seva yangu ya stdio ya `bs mcp` inaanza kwa usafi kutoka PowerShell au Bash?

Tuma ombi la JSON-RPC `initialize` likifuatiwa na `tools/list` kupitia `stdin` kwenda `bs mcp`, au endesha ukaguzi wa haraka wa Python katika [docs/mcp.md](../../docs/mcp.md). Unapaswa kuona zana moja tu (`bs_run`) ikirudishwa na `readOnlyHint: true` na makosa `0` ya stderr.

### Je, binari za Windows, macOS, na Linux zinafanana kiutendaji?

Ndiyo. Crate zote 14 hukusanywa katika mifumo yote mitatu ya uendeshaji na schema zinazofanana za `bs_run`, vitendo 53 rasmi, vipakiaji vya vifurushi, na bahasha za makosa za JSON. Tofauti ndogo zimewekwa tu kwenye backend za keyring za OS, saraka rasmi za kache, na usafi wa njia za Windows (`inherit_handles`, ukaguzi wa 8.3 denylist, na kurudia kubadilisha jina).

## 3. `bs_run` MCP, `batch` na Bajeti za Tokeni

### Usanifu wa MCP wa zana 1 `bs_run` ni upi?

Badala ya kusajili kadhaa za schema tofauti za zana za MCP kwenye kila prompt ya LLM, `bs mcp` inatoa zana moja tu inayoitwa `bs_run`. Wapigaji hupitisha `action` (mojawapo ya vitendo **53** rasmi) pamoja na vigezo vifupi vyenye aina au `params_json`, ikipunguza sana gharama ya tokeni za ufafanuzi wa zana huku ikihifadhi uwezo kamili katika kila crate ya kikoa.

### Kwa nini Beast Search ilibadilisha zana 48 tofauti za MCP na `bs_run`?

Kusajili schema 48 ndefu za JSON huchoma maelfu ya tokeni katika kila zamu hata wakati ajenti haitumii zana nyingi kati ya hizo. Ufafanuzi mmoja wa `bs_run` unakaa mfupi katika muktadha, unaungana na kadi za `action: "help"` zinazopakiwa inapohitajika (`<350` tokeni), na huondoa mkanganyiko wa kuchagua zana kwa modeli ndogo au za haraka.

### `bs_run` inatangaza vidokezo gani vya zana za MCP?

`bs_run` inatangaza `readOnlyHint: true`, `destructiveHint: false`, na `idempotentHint: true`. Vitendo vyote 53 vinasimamia semantiki za utekelezaji wa kusoma tu katika hali ya MCP (kwa mfano `watch` na `analytics` hukagua hali pekee, na `skill_search` inakataa uandishi wa diski usiotarajiwa isipokuwa iruhusiwe wazi).

### Je, schema ya JSON ya `bs_run` inaoana na vikaguzi vya `strict: true` function-calling?

Ndiyo. Uthibitishaji wa kiotomatiki wa `jsonschema` unathibitisha kuwa schema ya `bs_run` inaepuka miundo ya `oneOf`, `anyOf`, na `maxItems` inayokataliwa na vikaguzi vikali vya matokeo yaliyopangwa. Kila kipengele kilichotangazwa kinafuata aina zinazotabirika za JSON Schema ili API kali zikubali bila mabadiliko.

### `bs mcp` inatangaza matoleo yapi ya itifaki ya MCP?

`bs mcp` hutumia `2025-11-25` kwa chaguo-msingi wakati wa `initialize` na hutangaza `2026-07-28` na `2025-11-25` kupitia `server/discover`. Majibu tuli ya ugunduzi na orodha ya zana yanajumuisha kidokezo cha TTL ya kache (`DEFAULT_CACHE_TTL_MS = 300_000`) ili kuepuka upakiaji upya usio wa lazima.

### `action="help"` inawekaje matumizi ya tokeni chini?

Kuita `bs_run` na `action: "help"` (na `topic` / jina la kitendo cha hiari) kunarudisha kadi fupi chini ya tokeni `350` inayoeleza madhumuni ya kitendo, bendera muhimu, na mfano mdogo. Ajenti hulipia nyaraka za kina za vigezo kwa kitendo mahususi pekee wanachokaribia kukiendesha.

### `BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`, na `BS_DENY_ACTIONS` ni nini?

Ni vigezo vya mazingira vya kuanza upande wa seva vinavyosanidi `ActionPolicy` kwa `bs_run`. Kuweka `BS_POLICY_PROFILE=read-only` huondoa `watch`, `analytics`, na `local`; `BS_ALLOW_ACTIONS` huchukua orodha ya kuruhusu iliyotenganishwa na koma; na `BS_DENY_ACTIONS` huchukua orodha ya kuzuia iliyotenganishwa na koma.

### Mpangilio wa kipaumbele kati ya vigezo vya mazingira vya `ActionPolicy` ni upi?

Kipaumbele ni `deny_actions` > `allow_actions` > `profile`. Ikiwa kitendo kinatokea katika `BS_DENY_ACTIONS`, kinazuiwa hata kama pia kinatokea katika `BS_ALLOW_ACTIONS` au kinaruhusiwa na `BS_POLICY_PROFILE`.

### Nini kiliipata `bs_config` katika `v0.5.0`?

`bs_config` iliondolewa kutoka kwenye uso wa MCP kwa sababu kuruhusu ajenti wa AI kubadilisha sera wakati wa utekelezaji kungeharibu mipaka ya upendeleo mdogo. Uchujaji wa sera sasa unadhibitiwa kabisa na mwenyeji kupitia vigezo vya mazingira vya kuanza (`BS_POLICY_PROFILE`, `BS_ALLOW_ACTIONS`, `BS_DENY_ACTIONS`).

### `DEFAULT_MCP_MAX_CHARS` ni nini na kwa nini ipo?

`DEFAULT_MCP_MAX_CHARS` ni herufi `120_000`. Wakati wapigaji wanaacha `max_chars` na `budget_tokens` bila kuziweka, `bs mcp` inatumia kikomo hiki cha nje ili ukandamizaji na umwagaji kwenye diski (spill-to-disk) vifanye kazi kwa usafi kabla kurasa kubwa hazijafurisha vikomo vya fremu za JSON-RPC za stdio.

### `budget_tokens` inafanyaje kazi katika vitendo vya `bs_run`?

Kupitisha `budget_tokens` kunaiambia `bs` ikandamize, ipange, au ipunguze matokeo ya zana ili yatoshe takriban ndani ya bajeti hiyo ya tokeni. Inatumika kwa uthabiti katika mtiririko wa utafutaji, upakuaji, utoaji, utafiti, na batch ili ajenti wasiwahi kulipua dirisha lao la muktadha kwa ukurasa mmoja wenye kelele.

### Kuna tofauti gani kati ya `max_chars` na `budget_tokens`?

`max_chars` huweka kikomo halisi kigumu kwa herufi, huku `budget_tokens` ikilenga hesabu ya takriban ya tokeni za LLM na kuungana na ukandamizaji mahiri wa kimuundo (kuhifadhi vichwa vya habari, mipaka ya msimbo, na metadata ya kielekezi). Zote mbili huheshimu mipaka ya herufi za UTF-8 ili matokeo yasikate herufi ya baiti nyingi.

### `text_only: true` inafanya nini?

Kuwasha `text_only: true` huondoa mapambo ya markup, boilerplate ya metadata isiyo ya lazima, na umbizo la ishara ya chini kutoka kwenye majibu ya zana. Ni chaguo-msingi linalopendekezwa kwa mizunguko ya utafiti na ukaguzi ambapo ajenti anahitaji tu ukweli safi unaosomeka.

### `wrap_untrusted: true` inafanya nini?

Wakati `wrap_untrusted: true` inatumika, maandishi ya nje yanayorudishwa kutoka utafutaji wa wavuti, kurasa zilizopakuliwa, mipasho, au nyaraka za ndani hufungwa ndani ya mipaka ya wazi kupitia `delimit_untrusted`. Hiyo huwapa wenyeji wa LLM ishara ya kimuundo ya wazi inayotenganisha data tuli zilizopatikana na maelekezo yanayotekelezeka.

### `PageCache` hupangaje kurasa kwa nyaraka kubwa zilizopakuliwa?

`PageCache` hukata majibu makubwa sana katika nafasi salama za herufi za UTF-8 (`PAGE_CHARACTERS = 40_000` kwa ukurasa) na kurudisha kielekezi (cursor) ili wapigaji waweze kuchukua vipande vinavyofuata bila kuomba tena seva ya mbali. Upangaji wa kurasa huhifadhi kijachini cha kielekezi nje ya ukataji ili ajenti wasipoteze mahali walipokuwa.

### Je, `css_selector` bado inafaidika na `PageCache`?

Ndiyo. Katika `v0.5.0`, `tools_exec.rs` inaelekeza utoaji wa `css_selector` kupitia `PageCache` badala ya kupita kache. Hiyo inawaruhusu ajenti kukagua vipande au vichaguzi vingi vya waraka uleule uliopakuliwa haraka bila msongamano wowote wa mtandao unaojirudia.

### `snapshot_hash` ni nini katika majibu ya `PageCache`?

`snapshot_hash` ni hash ya maudhui inayotabirika iliyoambatanishwa na picha za kurasa zilizohifadhiwa kwenye kache. Inawasaidia ajenti kuthibitisha ikiwa usomaji mbili za kurasa zilitoka kwenye waraka uleule kamili au kama ukurasa wa msingi ulisasishwa kati ya maombi.

### `SessionDedup` inafanya nini wakati wa vipindi vya utafutaji wa zamu nyingi?

`SessionDedup` hufuatilia URL ambazo tayari zimejitokeza ndani ya kipindi cha sasa cha MCP ili maombi ya `search` au `search_batch` yanayorudiwa yaweze kuchuja URL za nakala kiotomatiki. Hiyo huokoa tokeni za muktadha na kusukuma uchunguzi kuelekea vyanzo vipya vinavyothibitisha.

### `coerce.rs` ni nini na inasaidiaje modeli ndogo?

`coerce.rs` husawazisha kasoro ndogo za hoja, kama nambari/boolean zilizofungwa kama maandishi, majina mbadala ya zamani ya zana, au sehemu za vifuniko zilizokosewa kidogo, kabla ya kutuma kwa crate ya Rust inayomiliki. Pia hutambua hoja zinazokinzana na kutoa ujumbe wa makosa wa kujiponya wakati ombi haliwezi kurekebishwa kwa usalama.

### Makundi 12 ya `params_json` yanafanyaje kazi?

Ili kuweka schema ya juu ya `bs_run` kuwa bapa na fupi chini ya hali ya JSON schema ya `strict: true`, vigezo vya hiari maalum kwa kikoa vinaweza kupitishwa ndani ya `params_json` kama mfuatano wa JSON. Kisambazaji kinathibitisha kitu kilichochanganuliwa kwa ukali dhidi ya schema inayotarajiwa ya kitendo lengwa na kinakataa funguo zisizojulikana au zinazokinzana na uchunguzi wa wazi.

### Nini hutokea ikiwa ajenti atapitisha JSON iliyoharibika ndani ya `params_json`?

Kisambazaji kinakataa JSON iliyoharibika mara moja na `ErrorEnvelope` iliyopangwa yenye `code`, `message`, `did_you_mean`, na `expected_schema`. Hakuna ombi la mtandao au athari ya kando inayotekelezwa wakati uchanganuzi wa vigezo unashindwa.

### `bs_run` `batch` ni nini na inaweza kuendesha hatua ngapi?

Kitendo cha `batch` hutekeleza grafu isiyo na mzunguko (DAG) ya hadi hatua **32** (`MAX_BATCH_STEPS = 32`) katika ombi moja. Hatua zinazojitegemea huendeshwa sambamba huku hatua zinazotegemea zikisubiri matokeo ya awali yanayorejelewa kupitia `depends_on` na `$prev.<id>`.

### Ni vitendo vingapi vya majani vinavyoruhusiwa ndani ya `batch`?

Vitendo **52** kati ya vitendo 53 rasmi vinaruhusiwa ndani ya hatua za `batch`. `batch` ya kujirudia ndani ya `batch` imepigwa marufuku waziwazi ili kuzuia viota visivyo na kikomo, kumalizika kwa stack, au mashambulizi ya ukuzaji.

### Ufafanuzi wa `$prev.<id>` unafanyaje kazi katika DAG za `batch`?

Weka `id` ya kipekee kwa hatua ya awali, itangaze katika orodha ya `depends_on` ya hatua ya baadaye, na urejelee matokeo yake kwa `$prev.<id>`. Ufafanuzi hufanya kazi katika kiwango cha AST ya JSON na uepukaji sahihi wa JSON ili maandishi hasidi ya wavuti yaliyorudishwa na hatua ya 1 yasiweze kuingiza funguo au sintaksia ya kiholela ya JSON katika hatua ya 2.

### Nini huzuia `batch` kuvuja siri au kuvuka mipaka ya uaminifu?

`batch` hulazimisha uzuiaji wa uchafuzi kwa kila zana (`is_taint_blocked_arg`): matokeo yanayotokana na hatua za mbali zisizoaminika hayawezi kuingizwa kwenye vigezo vya njia za ndani au nyeti katika `local.*`, `pkg.manifest`, `colors.from_image`, `design.lint`, `skill_search.{target,verify_pin}`, na `git.{target,subpath}`, ikiwa ni pamoja na ndani ya `params_json`. Usafishaji wa siri pia huondoa mifumo nyeti ya vitambulisho kabla ya kurudisha matokeo yaliyokusanywa ya hatua.

### Kwa nini matokeo ya `fetch` yasiyoaminika hayawezi kuingia kwenye `local` ndani ya DAG ya `batch`?

Kuruhusu maudhui ya ukurasa wa wavuti wa mbali kuchagua njia za mfumo wa faili wa ndani huunda mnyororo wa moja kwa moja wa prompt-injection kwenda wizi wa faili. Ufuatiliaji wa uchafuzi huzuia mtiririko huo wa data bila masharti hata kama mwendeshaji wa seva alisanidi wazi `allow_local_roots`.

### `MAX_CONCURRENT_PER_HOST` ni nini ndani ya `batch` na `fetch_batch`?

`MAX_CONCURRENT_PER_HOST` ni `2`. Hata wakati mpigaji anaomba `max_concurrency` ya juu zaidi ya kimataifa, `bs` hupunguza maombi ya wakati mmoja yanayolenga jina lilelile la mwenyeji ili kuepuka kugonga seva za asili au kusababisha vikomo vya papo hapo vya `429`.

### Muda wote wa kusubiri (timeout) wa utekelezaji wa DAG ya `batch` ni upi?

`total_timeout_ms` hutumia milisekunde `120_000` (dakika `2`) kwa chaguo-msingi. Hiyo inazuia mwenyeji mmoja wa juu aliyekwama au mnyororo mrefu wa utegemezi kufunga zamu ya ajenti milele.

### `outputs_by_id` inaweza kukua kiasi gani ndani ya utekelezaji wa `batch`?

Ramani ya kumbukumbu ya `outputs_by_id` ina kikomo cha `1 MiB` kwa jumla. Hiyo huweka kumbukumbu ndani ya mipaka chini ya DAG nzito za hatua 32 huku ikihifadhi muhtasari uliopangwa wa ukarimu kwa hatua zinazofuata za `$prev.<id>`.

### `select` na `compact` zinafanya nini ndani ya hatua ya `batch`?

`select` hutoa sehemu za JSON pekee unazohitaji kutoka kwa matokeo ya hatua kabla ya kuzipitisha mbele au kuzirudisha kwa modeli, na `compact` hupunguza maandishi marefu. Kuchanganya zote mbili huweka mtiririko wa utafiti wa hatua 32 kuwa wa haraka na ndani ya bajeti za tokeni.

### Ni lini ninapaswa kutumia `search_batch` badala ya `batch`?

Tumia `search_batch` wakati unataka tu kuendesha hadi maswali **5** huru ya utafutaji (`MAX_BATCH_QUERIES = 5`) sambamba na kukagua matokeo yaliyopangwa pamoja. Tumia `batch` unapohitaji vitendo tofauti (kama `search` → `fetch` → `extract` → `audit`) au uunganishaji wa utegemezi wa `$prev.<id>`.

### Ni lini ninapaswa kutumia `fetch_batch` badala ya `batch`?

Tumia `fetch_batch` wakati tayari una hadi URL **8** halisi (`MAX_BATCH_URLS = 8`) za kupakua na kutoa sambamba chini ya vikomo vya mwenyeji mmoja. Tumia `batch` wakati URL zinategemea hatua ya awali au zinachanganya vikoa vingi.

### Je, `fetch_batch` inapatikana kama amri ndogo yake ya CLI?

Hapana, `fetch_batch` ni kitendo cha MCP cha `bs_run` (na upungufu ulioandikwa kwenye uso wa CLI inayojitegemea, ambapo hati kwa kawaida huita `bs fetch` sambamba au hutumia `bs batch`). Matriki zote 4 za usawa wa SDK zinaandika tofauti hii wazi.

### `limit` chaguo-msingi na ya juu zaidi kwa `search` ni ipi?

`DEFAULT_LIMIT` ni matokeo `8` na `MAX_LIMIT` ni matokeo `20` kwa kila swali. Kurudisha matokeo 8 yaliyopangwa vizuri kunapata usawa bora kati ya upana wa matokeo na ufanisi wa tokeni kwa maswali mengi ya uandishi wa msimbo na utafiti.

### Kijisehemu cha utafutaji (snippet) kinaweza kuwa kirefu kiasi gani kabla ya kukatwa?

`MAX_SNIPPET` ni herufi `500`, baada ya hapo `bs` huongeza `"…"` kwa usafi kwenye mpaka wa herufi. Hiyo huweka orodha za utafutaji zikisomeka haraka bila kupoteza sentensi kuu yenye maneno ya swali.

### `MAX_MAP_URLS` na `MAX_MAP_TIMEOUT_MS` kwenye `map` ni nini?

`MAX_MAP_URLS` ni URL `100` zilizogunduliwa kwa kila ombi na `MAX_MAP_TIMEOUT_MS` ni milisekunde `30_000` (sekunde `30`). Chaguo-msingi hizo zinahakikisha uchoraji wa ramani ya tovuti unarudisha ramani za tovuti zilizopangwa na grafu za viungo haraka bila kutambaa vikoa vizima milele.

### Je, `bs_run` huondoa au kuhifadhi mipaka ya msimbo (code fences) inapokandamiza Markdown?

`bs-core::compact.rs` hufuatilia upana unaobadilika wa mipaka katika vichanganuzi vyote vitano vya mipaka ili vitalu vya msimbo visikatwe katikati kwa njia inayoharibu uonyeshaji wa Markdown unaofuata. Mifuatano ya taarifa inasafishwa kwa herufi salama za vitambulisho (`[a-zA-Z0-9_+#.-]`, max herufi 32).

### `bs mcp` inashughulikiaje `no_fallbacks`?

Wakati `no_fallbacks` imewashwa kwenye `McpConfig`, `bs` huruka mawakala mbadala wa watumiaji wa hakiki za viungo wakati asili inazuia jaribio la kwanza la upakuaji. Itumie unapotaka tabia kali ya mkakati mmoja wa HTTP katika mazingira nyeti ya kufuata sheria.

### Je, `bs mcp` inaweza kuunganishwa kwenye mwisho wa nje wa WebSocket CDP?

`McpConfig` inajumuisha `cdp_url` ya hiari (`ws://` au `wss://`) kwa wapigaji wanaotoa wazi mwisho wao wa DevTools wa kivinjari. Kwa chaguo-msingi ni `None` na Beast Search inafanya kazi 100% bila kivinjari.

### Nini hutokea wakati `bs mcp` inapopokea ujumbe wa JSON-RPC ulioharibika kupitia stdio?

Inarudisha kitu cha makosa cha JSON-RPC kilichoumbwa ipasavyo bila kuangusha kitanzi cha seva au kuharibu maombi yanayofuata kwenye mkondo uleule wa stdio. Stdout inabaki imetengwa kwa ukali kwa fremu halali za JSON-RPC.

### Kasi ya usambazaji wa ombi la zana la `bs_run` ikoje?

Katika kipimo cha nje ya mtandao cha MCP cha `v0.5.0` (maombi `200` ya mfululizo ya `bs_run` katika `benchmarks/v0.5.0.json`), `bs mcp` ilikamilisha initialize kwa `42.77 ms`, `tools/list` kwa `0.84 ms`, na ikahudumia maombi yote `200` kwa wastani wa `0.19 ms` (`p50`) na `0.27 ms` (`p95`) kwenye `11.83 MiB` RSS na makosa `0`.

### `bs mcp` hutumia RAM kiasi gani ikiwa imepumzika?

Baada ya `initialize`, `bs mcp` hushikilia takriban `10.86 MiB` RSS (`11.05 MiB` baada ya `tools/list` na `11.83 MiB` baada ya maombi `200` ya nje ya mtandao ya `bs_run`). Hiyo ni sehemu ndogo sana ya seva ya kawaida ya MCP inayotumia Chromium.

### Je, `bs mcp` huandika chochote kwenye diski kwenye `tools/list` au maombi ya `bs_run` ya kusoma tu?

Hapana. `tools/list`, `status`, `help`, na utafutaji wa kusoma tu huepuka kuunda faili za hali wakati hazipo kwenye diski, kuheshimu `readOnlyHint: true` na kufanya kazi ndani ya kontena za Docker za `--read-only`.

### Kuna tofauti gani kati ya `DEFAULT_LIMIT` na `max_chars` wakati wa kukwaruza majedwali makubwa ya HTML?

Majedwali makubwa huhifadhi vichwa vilivyopangwa vya bomba la Markdown (`| --- |`), hukataa majedwali ya mpangilio pekee, hushughulikia vichwa vya `<thead>` vya safu nyingi, na kuweka kikomo kwa rowspans kubwa sana (`>200` herufi) kabla ya kutumia `max_chars` au `budget_tokens`. Hiyo huhifadhi usomaji wa majedwali bila kupoteza maelfu ya tokeni kwenye vijazaji vya HTML vilivyofungwa.

### `bs mcp` inazuiaje majibu ya nakala ya `bs_run` kufurisha stdio?

Kila mwili unaotoka hupitia `DEFAULT_MCP_MAX_CHARS` (herufi `120_000`) pamoja na ukandamizaji wa `compact_output` wakati wapigaji wanaacha vikomo vilivyo wazi. Ikiwa mpigaji anahitaji zaidi ya waraka mkubwa sana, `PageCache` hutoa vielekezi vinavyotabirika vya kuendelea kwa nafasi ya herufi.

### Kuna tofauti gani kati ya `BS_POLICY_PROFILE=read-only` na `readOnlyHint: true`?

`readOnlyHint: true` ni kidokezo cha itifaki ya MCP kinachoeleza mkataba wa kutobadilisha wa `bs_run` katika vitendo vyote 53. `BS_POLICY_PROFILE=read-only` huenda hatua moja mbele kwa kuzima kabisa `watch`, `analytics`, na `local` ili ajenti asiweze hata kukagua faili za ndani, historia ya ufuatiliaji, au uchambuzi wa matumizi.

### Je, ninaweza kuzima kitendo kimoja chenye kelele au kisichotakiwa bila kuorodhesha vingine 52?

Ndiyo. Weka `BS_DENY_ACTIONS=local,osint` (ikigawanywa na koma) katika mazingira yako ya seva ya MCP. Kila kitendo kingine kinabaki kinapatikana kiotomatiki kwa sababu `deny_actions` inashinda wasifu kamili chaguo-msingi.

### Je, ninaweza kuonyesha sehemu ndogo tu ya vitendo kwa subagent maalum?

Ndiyo. Weka `BS_ALLOW_ACTIONS=search,fetch,extract,docs` katika usanidi wa seva ya MCP wa subagent huyo. Ni vitendo hivyo vinne pekee vitakavyotekelezwa; `action` nyingine yoyote itarudisha `ErrorEnvelope` safi ya sera iliyokataliwa.

### `BS_ALLOW_ACTIONS` na `BS_DENY_ACTIONS` huingilianaje na `batch`?

Kila hatua ndani ya DAG ya `batch` hukaguliwa binafsi dhidi ya `ActionPolicy` inayotumika. Ajenti hawezi kupitisha kwa siri kitendo kilichokataliwa ndani ya orodha ya hatua za `batch` ili kupita vikwazo vya kuanza.

### Je, `bs_run` husawazisha majina ya zamani ya vitendo kiotomatiki?

Ndiyo. `normalize_tool_name` huunganisha vitenganishi vya zamani au tahajia za CLI zenye kistari (kama `site-check` → `site_check` au `skill-search` → `skill_search`) kwa jina rasmi la kitendo chenye mstari chini kwa usafi.

### `recipes/*.json` zinahusianaje na DAG za `batch`?

Kila faili katika `recipes/` ni ramani ya mtiririko wa kazi wa hatua nyingi iliyochaguliwa inayoweza kutekelezwa moja kwa moja na `bs` au kurekebishwa kuwa ombi la DAG la `batch` ya `bs_run`. Mifano ni pamoja na `security-advisory-brief.json`, `founder-launch-scan.json`, na `paper-code-audit.json`.

### Ninawezaje kuendesha seva ya Streamable HTTP MCP kwa usalama kwenye localhost?

Pitisha `bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"`. Funga kila wakati kwenye `127.0.0.1` (sio `0.0.0.0`) isipokuwa umeweka wazi ukomeshaji wa TLS na uthibitishaji thabiti mbele yake.

### Je, `bs mcp --http` inakubali maombi bila tokeni ya bearer inayolingana wakati `--auth-token` imewekwa?

Hapana. Maombi yanayokosa au yasiyolingana na tokeni ya bearer iliyosanidiwa yanakataliwa mara moja kabla ya kuita kitendo chochote cha `bs_run`.

### Nini hutokea ikiwa hatua ya `batch` itashindwa katikati ya DAG ya hatua 32?

Kulingana na utegemezi wa hatua, matawi huru hukamilika huku hatua za chini zinazotegemea `id` iliyoshindwa zikiripoti hitilafu ya juu kwa usafi bila kumeza makosa kimyakimya. Kila hatua huhifadhi hali yake iliyopangwa na bahasha ya makosa.

### `WorkLimiter` inailindaje `bs mcp` dhidi ya mzigo kupita kiasi?

`WorkLimiter` inaweka kikomo kwa shughuli nzito za wakati mmoja ndani ya mchakato wa seva ya MCP ili mlipuko wa maombi ya zana sambamba usiweze kumaliza soketi za OS, vitambulishi vya faili, au kumbukumbu.

### Je, majibu ya `bs_run` yanatabirika unaposoma vyanzo vya nje ya mtandao?

Ndiyo. Vitendo vya nje ya mtandao (`status`, `help`, `apis`, `free`, `fonts`, `colors`, `git`, `local`, na vipande vya `PageCache` vilivyohifadhiwa kwenye kache) hutoa matokeo thabiti yaliyopangwa kwa ingizo zinazofanana.

### Je, `bs_run` inasaidia vidokezo vya umbizo la matokeo ya `extract` ndani ya `fetch`?

Ndiyo. Wapigaji wanaweza kuomba Markdown, maandishi, au miundo iliyopangwa kwenye `fetch` (au kuelekeza moja kwa moja kwa `extract`) na kutumia uchujaji wa `css_selector` moja kwa moja dhidi ya picha za HTML zilizohifadhiwa kwenye kache.

### Ajenti anawezaje kuthibitisha ikiwa matokeo ya kitendo yalikatwa?

Kagua kijachini cha upangaji kurasa/ukataji kilichotolewa nje ya kipande cha mwili kilichokatwa. Wakati `PageCache` ina maudhui zaidi yaliyobaki, kijachini hutoa kigezo kamili cha nafasi inayofuata ili kuendelea kusoma.

### Kwa nini `bs mcp` inajumuisha `onboarding_hint()` inapoombwa pekee?

Kuweka `show_onboarding_hint` kuwa ya hiari huzuia kuingiza maandishi ya kukaribisha yanayorudiwa katika kila kipindi cha CI cha kiotomatiki au ajenti wa uzalishaji. Inapowashwa kwenye uendeshaji wa kwanza, inachapisha chaguo nne fupi bila vidokezo vya funguo/OTP na kuonyesha jinsi ya kuzima kupitia `bs config set first_run_seen true`.

### Ninawezaje kutatua ni schema ipi halisi ya kitendo cha `bs_run` ambayo mteja anaiona?

Ita `bs mcp`, tuma ombi la JSON-RPC `tools/list`, na ukague kitu cha `inputSchema` kilichorudishwa kwa `bs_run`. Unaweza kuthibitisha schema hiyo nje ya mtandao wakati wowote dhidi ya sheria za `strict: true` JSON schema kwa `jsonschema` ya kawaida ya Python.

## 4. Vitendo Vyote 53 Rasmi

### Kitendo cha `search` kinafanya nini?

Kitendo cha `search` huuliza injini nyingi za utafutaji za umma bila funguo za API na kurudisha matokeo yaliyopangwa, bila nakala, yenye vichwa, URL, na vijisehemu vifupi. Kinatumia matokeo `8` kwa chaguo-msingi (`MAX_LIMIT = 20`) na huweka kikomo cha herufi `500` kwa kijisehemu ili majibu yabaki mafupi ndani ya madirisha ya muktadha ya ajenti.

### Ni vigezo na vichujio vipi vinavyofanya kazi na `search`?

Unapitisha `query` pamoja na `limit`, `text_only`, `max_chars`, `budget_tokens`, na `wrap_untrusted` za hiari, pamoja na vichujio vya kikoa (kupitia `params_json`) kama upya, lugha, au upeo wa tovuti. Wakati `SessionDedup` inatumika ndani ya MCP, maswali yanayorudiwa huficha URL ambazo tayari zimejitokeza mapema katika kipindi.

### `search` inashughulikiaje matokeo matupu, vikomo vya kasi, au hali ya nje ya mtandao?

Ikiwa injini moja ya juu itarudisha `429 Retry-After` au kuzuia laini, `search` hurejea kwenye injini nyingine zenye afya badala ya kushindwa mara moja. Chini ya `BS_OFFLINE=1`, inarudisha bahasha safi ya makosa ya nje ya mtandao badala ya kukwama kwenye soketi za mtandao.

### Kitendo cha `search_batch` kinafanya nini?

`search_batch` hutekeleza hadi maswali `5` huru ya utafutaji (`MAX_BATCH_QUERIES = 5`) sambamba na kukusanya matokeo yake yaliyopangwa chini ya ombi moja la MCP. Inaokoa safari za kwenda na kurudi unapohitaji ufunikaji wa pembe nyingi wa mada (kwa mfano nyaraka, matatizo, na mabadiliko kwa wakati mmoja).

### Ni lini ninapaswa kuchagua `search_batch` badala ya `batch`?

Tumia `search_batch` wakati kila hatua ni swali huru la utafutaji wa wavuti lisilo na utegemezi kati ya matokeo. Badilisha kwenda `batch` ikiwa hatua za baadaye zinapaswa kupakua URL zilizogunduliwa na utafutaji wa awali kwa kutumia `$prev.<id>`.

### Kitendo cha `fetch` kinafanya nini?

`fetch` hupakua URL lengwa ya HTTP/HTTPS kwa kutumia uigaji wa TLS na ufungaji wa DNS wa SSRF salama wa `PinnedResolver`, kisha hurudisha Markdown safi, maandishi wazi, au HTML ghafi. Inaheshimu uelekezaji upya kwa usalama kwa kuondoa vichwa nyeti kwenye mabadiliko ya asili na kukagua upya kila hatua dhidi ya CIDR za faragha/metadata zilizozuiwa.

### `fetch` inaingilianaje na `PageCache` na `css_selector`?

Kurasa zilizopakuliwa huhifadhiwa ndani ya `PageCache` na kupangwa kwa vipande salama vya herufi `40_000` za UTF-8 na `snapshot_hash` inayotabirika. Kupitisha `css_selector` hugonga `PageCache` moja kwa moja ili uweze kuuliza sehemu tofauti za DOM za ukurasa uleule bila kuupakua tena kupitia mtandao.

### Nini hutokea wakati `fetch` inapokutana na anwani ya IP iliyozuiwa au ya faragha?

`bs-core::ssrf` hukataa loopback, mitandao ya faragha ya RFC 1918, miisho ya metadata ya link-local (pamoja na `168.63.129.16/32`), masafa ya nyaraka yaliyohifadhiwa (`3fff::/20`, `2001:20::/28`), na njia za kupita za IPv4-mapped IPv6. Inarudisha bahasha wazi ya makosa ya SSRF kabla ya kufungua soketi kwenye lengo lililozuiwa.

### Kitendo cha `fetch_batch` kinafanya nini?

`fetch_batch` huchukua hadi URL `8` (`MAX_BATCH_URLS = 8`) kwa wakati mmoja ndani ya ombi moja la `bs_run` huku ikilazimisha `MAX_CONCURRENT_PER_HOST = 2`. Kila ingizo linaripoti mwili wake uliotolewa au bahasha ya makosa ili ukurasa mmoja wa polepole au `404` usitupe matokeo mengine saba.

### Kwa nini `fetch_batch` imewekewa kikomo cha URL 8 na maombi 2 ya wakati mmoja kwa mwenyeji?

Kuweka kikomo kwa ukubwa wa kundi na maombi ya wakati mmoja kwa mwenyeji kunalinda bajeti yako ya vitambulishi vya faili za ndani na seva za asili dhidi ya dhoruba za maombi za bahati mbaya. Pia huweka majibu yaliyounganishwa yakidhibitiwa ndani ya `DEFAULT_MCP_MAX_CHARS`.

### Kitendo cha `extract` kinafanya nini?

`extract` hugeuza kurasa za HTML, JSON, XML, CSV, TOML, YAML, na PDF za safu ya maandishi kuwa Markdown safi au data iliyopangwa kwa kutumia vichanganuzi vya Rust salama. Inaendesha injini moja ya usafishaji wa usomaji (`dom_smoothie` iliyounganishwa na `prune.rs`), huhifadhi uadilifu wa mipaka ya msimbo, na inasaidia ukataji wa JSON wa `jaq-core`.

### `extract --mode structured` inarudisha nini?

Kupitisha `--mode structured` hutoa metadata iliyopangwa, `JSON-LD`, kadi za Open Graph/Twitter, majedwali, hydration blobs, na sehemu zenye alama za uhakika (`0.0..1.0`). Inafanya kazi sawa nje ya mtandao kwenye maudhui ya ndani au picha za HTML bila kupakua modeli yoyote ya neva.

### `extract` inashughulikiaje misemo ya `jaq` kwa usalama?

Tathmini ya `jaq-core`/`jaq-std`/`jaq-json` hulazimisha orodha kali ya AST inayopiga marufuku vitanzi visivyo na kikomo (`while`, `until`, `repeat`), mabomu ya kujirudia, na kazi za I/O. Ukubwa wa ingizo, hesabu za matokeo, na baiti za matokeo zimewekewa kikomo ili misemo hasidi isiweze kukwama au kumaliza kumbukumbu.

### Kitendo cha `map` kinafanya nini?

`map` hugundua uongozi wa URL wa tovuti kwa kuchanganya sitemaps, vidokezo vya `robots.txt`, na upitiaji mdogo wa viungo hadi `MAX_MAP_URLS = 100` ndani ya `MAX_MAP_TIMEOUT_MS = 30_000`. Inasawazisha URL kwa ukali kuruka vigezo vya ufuatiliaji na mitego ya crawler huku ikitambua faili za `AGENTS.md` zinapokuwepo.

### Je, `map` hulazimisha ukaguzi wa SSRF kwenye malengo ya uelekezaji upya yaliyogunduliwa?

Ndiyo. Kila upakuaji wa sitemap na kuruka kwa uelekezaji upya hupitia `PinnedResolver` na usawazishaji wa URL kabla ya kuingia kwenye mpaka wa crawl, kuhakikisha sitemap hasidi haiwezi kuidanganya `bs` kuchunguza anwani za ndani za mwenyeji.

### Kitendo cha `research` kinafanya nini?

`research` huandaa muhtasari uliopangwa na wenye manukuu katika maswali mengi ya wavuti yaliyothibitishwa kwa kutumia BM25F mseto na reciprocal-rank fusion (RRF), uondoaji wa nakala wa MinHash, na upakiaji unaozingatia tokeni. Inapa kipaumbele madai ya msingi, mapya, na thabiti badala ya kurudia blogu moja ya ubora wa chini.

### `research` inashughulikiaje `--budget-tokens` na `--offline`?

Kupitisha `--budget-tokens` hufungasha ushahidi wa thamani ya juu zaidi kwa kuhifadhi mwanzo-kati-mwisho na `source_refs` za kiwango cha kitalu ili manukuu yabaki sawa chini ya vikomo vikali. Chini ya `--offline`, `research` inafanya kazi tu juu ya vyanzo vilivyohifadhiwa kwenye kache au vilivyotolewa bila trafiki yoyote ya mtandao kwenda nje.

### Ni nini kinachofanya `research` iwe tofauti na ombi moja la `search`?

`search` inarudisha orodha bapa ya viungo na vijisehemu kwa swali moja. `research` hupanua pembe, huondoa nakala za kurasa zinazofanana, hukagua makubaliano ya vyanzo vingi, huondoa kelele za boilerplate, na kutengeneza kifurushi cha utafiti chenye manukuu kilicho tayari kwa kufikiri mara moja.

### Kitendo cha `batch` kinafanya nini?

`batch` hutekeleza hadi hatua `32` za mtiririko wa kazi kama DAG yenye `id`, `depends_on`, ufafanuzi wa JSON-escaped wa `$prev.<id>`, `select`, na `compact`. Hatua zinazojitegemea huendeshwa sambamba ndani ya `MAX_CONCURRENT_PER_HOST = 2` na muda wote wa kusubiri wa `120_000 ms`.

### Je, `batch` inaweza kujiita yenyewe kwa kujirudia?

Hapana. `batch` ya kujirudia imeondolewa kutoka kwa vitendo `52` vya majani vinavyoruhusiwa katika `BS_RUN_BATCH_ACTIONS`. Kuita `batch` ndani ya hatua ya `batch` kunarudisha kosa safi la uthibitishaji mara moja.

### Je, `batch` inaheshimu `allow_local_roots` na uzuiaji wa uchafuzi?

Ndiyo. Matokeo kutoka hatua za mbali hutiwa alama ya uchafuzi ili yasiweze kuingizwa katika hoja za njia ya ndani (`local.*`, `pkg.manifest`, `colors.from_image`, `design.lint`, `skill_search.{target,verify_pin}`, `git.{target,subpath}`). Kila hatua pia hukaguliwa binafsi dhidi ya `ActionPolicy`.

### Kitendo cha `git` kinafanya nini?

`git` hukagua hazina ndani ya kompyuta au kupitia metadata ya umma kwa anatomia ya usanifu, umuhimu wa faili wa PageRank, vidokezo vya ADR, tofauti za vyombo vya kisemantiki (`skeleton.rs`, zero C FFI), maswali ya historia ya commit (`--since`, `--author`, `--path`), na risiti za `estimated_tokens_saved`. Pia inaonyesha `AGENTS.md` na ukaguzi wa miongozo ya changelog/SemVer.

### Je, `git` imefungwa na `allow_local_roots` katika hali ya MCP?

Ndiyo. `ingest`, `diagram`, na `wiki` zote huthibitisha njia za ndani dhidi ya `allow_local_roots` bila uvujaji wa `.exists()` oracle wakati njia iko nje ya mizizi inayoruhusiwa. Kwa chaguo-msingi (`allow_local_roots = []`), ukaguzi wa hazina ya ndani unakataliwa kwa usafi katika hali ya MCP hadi utakapokubaliwa.

### `git` inashughulikiaje ufichaji wa siri na waandishi wanaokosekana?

`git` huficha siri zilizogunduliwa kwa chaguo-msingi isipokuwa ibatilishwe wazi kupitia CLI (`--no-redact`), na hushughulikia commits za `author: null` kwa kujilinda bila kuanguka.

### Kitendo cha `docs` kinafanya nini?

`docs` hupakua nyaraka za sasa za mifumo, maktaba, lugha, na API kutoka sajili rasmi na fahirisi za nyaraka za moja kwa moja bila kutegemea data za zamani za mafunzo ya modeli. Inatoa vijisehemu vifupi vya Markdown na mifano ya msimbo iliyolengwa kwa swali.

### Ni marejeo gani ya nje ya mtandao au yaliyochaguliwa yanayosaidia utafutaji wa moja kwa moja wa `docs`?

Pamoja na vyanzo vya moja kwa moja, `docs` huunganisha mifumo na metadata kwa mifumo ikolojia ya nyaraka za wasanidi ikiwa ni pamoja na mifano mifupi ya mtindo wa `tldr-pages`, metadata ya uoanifu wa vivinjari, na marejeo ya maktaba ya kawaida. Kila upakuaji wa nje hutii ukaguzi wa SSRF (`PinnedResolver`).

### Nini hutokea ikiwa `docs` haiwezi kupata kifurushi kinacholingana kamili?

Inarudisha mapendekezo safi ya wagombea na vidokezo vya kujiponya vya `did_you_mean` badala ya kutunga saini za API zisizopo.

### Kitendo cha `pkg` kinafanya nini?

`pkg` hukagua metadata ya vifurushi vya programu, leseni, ishara za zamani/usalama, na kufuata sera katika mifumo ikolojia. Kwenye CLI inasaidia ukaguzi wa `--sbom`, `--policy`, `--allow-copyleft`, na `--lint-actions` kwa usafi wa mnyororo wa ugavi wa hazina.

### Kwa nini `pkg` `manifest` imezuiwa wakati `allow_local_roots` ni tupu?

Kusoma faili ya manifest ya ndani (`package.json`, `Cargo.toml`, `pyproject.toml`) hugusa mfumo wa faili wa mwenyeji, kwa hivyo hali ya MCP inalazimisha `allow_local_roots` na uzuiaji wa uchafuzi sawa na `local`.

### Je, `pkg` inafanya kazi kwa usafi nje ya mtandao kwa ukaguzi wa manifest ya ndani?

Ndiyo, wakati `allow_local_roots` inajumuisha saraka ya mradi, ukaguzi tuli wa manifest na sera za leseni hufanyika nje ya mtandao bila kuita sajili za nje.

### Kitendo cha `dataset` kinafanya nini?

`dataset` hutafuta hifadhidata za wazi kwenye lango za umma kwa upangaji upya wa vyanzo vingi, mwonekano wa leseni, vijisehemu vya hakiki, na ukaguzi wa ubora uliochochewa na schema za metadata za kisasa za orodha ya data (mmiliki, sehemu za schema, upya).

### Je, `dataset` hupakua faili kubwa za mafunzo za gigabaiti kiotomatiki?

Hapana. `dataset` inabaki kuwa ya kusoma tu na metadata-kwanza, inaonyesha URL, leseni, schema, na hakiki fupi ili uamue wazi ikiwa na wapi pa kupakua faili kamili.

### Kitendo cha `apis` kinafanya nini?

`apis` hutafuta saraka za API za umma zilizochaguliwa zinazojumuisha maelfu ya vituo vyenye mahitaji ya auth, hali ya HTTPS, vidokezo vya CORS, na uchujaji wa kategoria. Inafanya kazi haraka na kusoma tu kwa kutumia data za orodha ya ndani ili ugunduzi usigharimu ucheleweshaji wowote wa mtandao.

### Je, `apis` inaweza kusaidia kupata API zisizo na funguo kwa ajili ya uundaji wa mifano?

Ndiyo. Unaweza kuchuja moja kwa moja kwa API zisizohitaji ufunguo wa API (`auth: none`) ili kuunganisha mifumo ya kuanzia isiyo na gharama haraka kwa hati, ajenti, au hackathons.

### Kitendo cha `free` kinafanya nini?

`free` huvinjari zana za wasanidi za kiwango cha bure zilizochaguliwa, watoa huduma za kupangisha, hifadhidata, huduma za CI, na mbadala za chanzo huria. Inasaidia timu kujenga usanifu usio na gharama bila kuchimba machapisho ya zamani ya bei.

### Je, `free` inafanya kazi nje ya mtandao bila ufikiaji wa intaneti?

Ndiyo. Kwa sababu inauliza orodha zilizochaguliwa zilizounganishwa, `free` inafanya kazi mara moja nje ya mtandao na kutoa matokeo thabiti yaliyopangwa.

### Kitendo cha `ui` kinafanya nini?

`ui` hutafuta maktaba za vipengele vya UI zilizochaguliwa, mandhari za awali, mifumo ya mpangilio, na vizuizi vya ujenzi wa muundo vilivyolenga ubadilishaji. Inawasaidia ajenti na wasanidi kuchagua mapishi ya vipengele vinavyofikika na vinavyoendana kabla ya kuandika msimbo wa frontend.

### Je, `ui` ni ya kusoma tu na inaweza kufanya kazi nje ya mtandao?

Ndiyo. Inauliza orodha za muundo zilizounganishwa ndani ya kompyuta bila kuandika faili kwenye mradi wako au kufanya maombi ya mtandao kwenda nje.

### Kitendo cha `fonts` kinafanya nini?

`fonts` huchunguza uunganishaji wa uchapaji wa chanzo huria, metadata ya fonti zinazobadilika, na mapendekezo ya mizani ya aina ya CSS inayotiririka. Inazingatia kabisa fonti za wavuti zenye leseni huria zilizo tayari kwa matumizi ya haraka ya uzalishaji.

### Je, `fonts` hupakua binari za fonti kwenye kompyuta yangu?

Hapana. `fonts` inarudisha metadata, vidokezo vya CSS `@import`/uunganishaji, na uwiano wa mizani bila kuandika faili za `.woff2` au `.ttf` kwenye diski.

### Kitendo cha `colors` kinafanya nini?

`colors` hutoa paleti za rangi zinazofikika, huthibitisha uwiano wa utofautishaji wa WCAG, na kuhesabu mizani ya vivuli yenye usawa. Inasaidia ukaguzi wa rangi na ukaguzi wa paleti ndani kabisa ya kompyuta.

### Kwa nini `colors` `from_image` imefungwa na `allow_local_roots`?

Kwa sababu `from_image` inasoma njia ya faili ya picha kutoka diski, hali ya MCP inathibitisha njia hiyo dhidi ya `allow_local_roots` na kuzuia uingizaji wa uchafuzi usioaminika wa `$prev` kutoka `batch`.

### Kitendo cha `design` kinafanya nini?

`design` hunasa nafasi, tokeni za rangi, uongozi wa uchapaji, na ishara za mfumo wa muundo kutoka tovuti za moja kwa moja au hukagua ingizo za tokeni za muundo wa ndani kuwa vipimo vilivyopangwa. Inaunganisha ukaguzi wa muundo na uandishi wa tokeni za Tailwind/CSS kwa usafi.

### Usalama wa `design` `lint` unadhibitiwaje katika hali ya MCP?

Inapokagua njia ya faili ya ndani, `design` hulazimisha `allow_local_roots` na uzuiaji wa uchafuzi wa `batch` ili maudhui ya URL ya mbali yasiweze kuchunguza faili zisizoruhusiwa za ndani.

### Je, `design` inahitaji Chromium isiyo na kichwa?

Hapana. Inakagua HTML/CSS iliyopakuliwa moja kwa moja katika Rust salama, ikiepuka ucheleweshaji wa kuanza kivinjari na matumizi makubwa ya kumbukumbu.

### Kitendo cha `audit` kinafanya nini?

`audit` hufanya ukaguzi wa SEO, GEO (uboreshaji wa injini za uzalishaji), AEO (uboreshaji wa injini za majibu), ufikiaji, mapungufu ya maneno muhimu, na orodha tuli ya usalama kwenye kurasa za wavuti na miundo ya tovuti. Kwenye CLI, `--format sarif` hutoa JSON ya kawaida ya SARIF kupitia `serde-sarif`.

### Je, `audit` inajumuisha sheria tuli za orodha ya usalama wa front-end na API?

Ndiyo. Orodha yake inajumuisha sheria zilizopangwa za utayari wa Schema.org/GEO, mbinu bora za HTML/meta, vidokezo vya ufikiaji, na mifumo mibaya ya kawaida ya usalama wa API bila kutuma mizigo ya uharibifu.

### Je, `audit` ni salama kuendeshwa dhidi ya tovuti ambazo humiliki?

Ndiyo. `audit` ni tuli kabisa, inasoma HTML ya umma, vichwa, na metadata kama kivinjari cha kawaida au crawler na haitekelezi kamwe majaribio ya unyonyaji au fuzzing hai.

### Kitendo cha `news` kinafanya nini?

`news` hukusanya mipasho ya RSS, Atom, na JSON kwa kutumia `quick-xml` ya Rust salama (inayokataa DTD/entity, kina `<= 16`) na `feed-rs`, pamoja na muhtasari wa mielekeo na orodha za mipasho ya habari iliyochaguliwa. Inachukua nafasi ya crate ya zamani ya `bs-news` ndani ya `bs-social::news`.

### `news` inawekeaje kikomo usambazaji wa mipasho ya OPML?

Upakiaji wa OPML hutumia ufahirisi wa uvivu wa mtiririko na huweka kikomo cha maswali kwa mipasho `25` (`truncated_feed_cap: 25`) huku ikiashiria URL za akiba wazi (`url_is_fallback: true`). Hiyo inazuia orodha kubwa ya OPML kukwamisha ombi moja la utafutaji.

### Je, `news` ni salama dhidi ya mabomu ya upanuzi wa vyombo vya XML (billion-laughs)?

Ndiyo. Uchanganuzi wa `quick-xml` unakataa wazi `Event::DocType`, huzuia upanuzi wa entity, na hulazimisha dari kali ya kina cha kiota (`<= 16`) katika kila mpasho na chanzo cha OPML.

### Kitendo cha `reddit` kinafanya nini?

`reddit` huchukua machapisho ya umma ya Reddit, mada, na mijadala ya maoni kwa kutumia maporomoko ya akiba ya wakati mmoja (`MAX_CONCURRENT_PER_HOST = 2`). Inatofautisha kwa usafi kati ya orodha tupu ya matokeo (`[]`) na upakuaji ulioshindwa/kuzuiwa (`None`).

### Je, `reddit` inahitaji funguo za API za Reddit?

Hakuna ufunguo wa API wa lazima unaohitajika kwa njia za usomaji za umma. Ikiwa kituo kinapunguza kasi au kuzuia ombi lisilo na uthibitishaji, `reddit` hupitia njia za akiba za umma zinazoruhusiwa na kutoa bahasha ya makosa ya uaminifu ikiwa njia zote zimefungwa.

### `reddit` inashughulikiaje mada ndefu sana za maoni?

Inaondoa nakala za maingizo ya `Comment`, huhifadhi mwili wenye ishara ya juu zaidi na maoni yaliyofungwa, na huheshimu `budget_tokens` na `max_chars` ili mada kubwa sana zisifurishe muktadha wa ajenti.

### Kitendo cha `youtube` kinafanya nini?

`youtube` huchukua metadata ya video za umma, maelezo ya `oEmbed`, sura, `heatMarkers`, usawazishaji wa vitambulisho vya Shorts/embed/live, na nyimbo za manukuu bila kuendesha kivinjari kisicho na kichwa. URL za manukuu zinafichwa kwenye kumbukumbu za debug kupitia umbizo la Rust `1.101` `field_with`.

### Nini hutokea wakati video ya YouTube inahitaji uthibitishaji au tokeni ya PO?

Badala ya kushindwa kimyakimya au kujaribu kupita milango ya kuzuia bot, `youtube` inaripoti bendera za hali za wazi kama `auth_or_challenge_gated` au `potoken_required` ili wapigaji wajue mara moja kwa nini manukuu au metadata hazikupatikana.

### Je, `youtube` hupakua faili za video au sauti kiotomatiki?

Hapana. Kitendo cha `youtube` kinabaki kuwa metadata- na nakala-kwanza katika hali ya MCP; mtiririko wowote wa hiari wa media-sidecar ni wa kujichagulia kabisa kwenye CLI na uko nje ya maombi chaguo-msingi ya kusoma tu.

### Kitendo cha `social` kinafanya nini?

`social` husoma mazungumzo ya umma kwenye majukwaa wazi ya microblog na shirikishi kama Bluesky, Mastodon, Lemmy, PieFed, Mbin, Misskey, na chaneli za umma za Telegram `/s/`. Inasawazisha machapisho kuwa schema thabiti kwa ufuatiliaji wa majukwaa mengi.

### Je, `social` huwahi kupita kuta za kuingia au akaunti za faragha?

Hapana. Vituo vya umma hufanya kazi bila funguo, na majukwaa yaliyofungwa hurudisha hali za uaminifu za kufungwa/kuhitaji uthibitishaji isipokuwa mtumiaji ameweka wazi kipindi cha hiari cha akaunti ya muda kupitia `bs auth`.

### Kitendo cha `doomscroll` kinafanya nini?

`doomscroll` hutoa muhtasari wa haraka wa ishara ya juu katika mijadala ya hivi karibuni ya umma ya teknolojia, jamii, na jumuiya kwa mada. Inaondoa nakala za viungo vilivyochapishwa kwingine na kupanga mada zinazochipuka bila kuhitaji usanisi wa LLM.

### `doomscroll` inaepukaje kurudisha taka zenye kelele zisizohusiana na mada?

Inachanganya uchujaji wa upya wa vyanzo vingi na usawazishaji wa URL, vikomo vya utofauti wa kikoa, na ukataji mfupi wa vijisehemu ili upate muhtasari mzuri kwa ombi moja.

### Kitendo cha `intent` kinafanya nini?

`intent` hutambua mijadala ya nia ya ununuzi, malalamiko ya vipengele, changamoto, na ulinganifu wa bidhaa kwenye majukwaa na jumuiya za umma kwa kutumia ishara za kihisabati za hisia na nia (`BuyingIntent`). Inafaa kwa uthibitishaji wa bidhaa na utafiti wa ushindani.

### Je, `intent` inafanya kazi vizuri kwa kupata mbadala za chanzo huria?

Ndiyo. Inaungana kwa usafi na fahirisi iliyochaguliwa ya mbadala za chanzo huria na ishara za malalamiko ya jamii ili kuonyesha kile watumiaji hawapendi kuhusu zana na ni mbadala zipi wanazopendekeza.

### Kitendo cha `communities` kinafanya nini?

`communities` hugundua jumuiya za umma zinazofanya kazi, majukwaa, subreddits, na seva za umma zinazohusiana na sekta au neno muhimu. Inarudisha maelezo mafupi, ishara za shughuli, na URL za moja kwa moja.

### Je, matokeo ya `communities` yanahakikishwa kuwa ya umma na ya kusoma tu?

Ndiyo. `communities` huorodhesha tu saraka na metadata za jumuiya zinazoweza kugunduliwa hadharani, haijiungi kamwe na seva, haichapishi ujumbe, au kugusa vikundi vya faragha vya mwaliko pekee.

### Kitendo cha `media` kinafanya nini?

`media` hutafuta picha za hisa za bure zenye leseni huria, video, vekta, na aikoni kwa tovuti, slaidi, na mifano. Kila matokeo huhifadhi metadata ya chanzo/sifa ili uweze kuthibitisha haki za matumizi kabla ya kusambaza rasilimali.

### Je, `media` huandika faili za picha au video kwenye diski katika hali ya MCP?

Hapana. Inarudisha metadata iliyopangwa, vipimo, maelezo ya leseni, na URL kwa usomaji tu.

### Kitendo cha `music` kinafanya nini?

`music` hutafuta nyimbo za muziki za wazi/za umma, marejeo ya mashairi, vituo vya redio za mtandaoni, na athari za sauti za bure (SFX) katika vyanzo vilivyochaguliwa. Inarudisha metadata na viungo vya vyanzo bila kupakua faili za sauti kiotomatiki.

### Je, matokeo ya `music` yana leseni ya matumizi ya kibiashara kiotomatiki?

Hapana. Kwa sababu leseni hutofautiana kulingana na wimbo na mtoa huduma (kwa mfano CC0, CC-BY, au hakiki pekee), kagua kila wakati kiungo cha leseni/sifa kilichorudishwa kabla ya kuweka sauti katika toleo la kibiashara.

### Kitendo cha `papers` kinafanya nini?

`papers` hutafuta machapisho ya awali ya kitaaluma na fahirisi za kielimu ikiwa ni pamoja na arXiv, bioRxiv, medRxiv, Crossref, na OpenAlex, ikirudisha muhtasari, waandishi, DOI, na viungo vya asili. Inasaidia wasaidizi safi wa uhamishaji wa manukuu kama BibTeX na RIS.

### `papers` inaondoaje nakala za machapisho ya awali na matoleo ya majarida yaliyochapishwa?

Inasawazisha DOI, vichwa, na orodha za waandishi katika vyanzo vyote ili chapisho la awali na rekodi yake inayolingana ya Crossref yasitumie nafasi mbili za matokeo katika bajeti ndogo ya tokeni.

### Kitendo cha `papers` kinafanya nini wakati makala iko nyuma ya ukuta wa malipo (paywall)?

Inarudisha metadata rasmi, muhtasari, DOI, na viungo vya ufikiaji wazi (vinapopatikana) kwa uaminifu, haijaribu kamwe kupita kuta za malipo au kuta za kuingia za wachapishaji.

### Kitendo cha `patents` kinafanya nini?

`patents` hutafuta rekodi za hataza za umma na metadata kwa uchunguzi wa sanaa ya awali, utafutaji wa waliokabidhiwa, na ratiba za uwasilishaji. Inarudisha muhtasari safi uliopangwa na URL rasmi za vyanzo bila kuhitaji usajili wa hifadhidata ya hataza za kibiashara.

### Je, `patents` hutoa ushauri wa kisheria wa uhuru wa kufanya kazi?

Hapana. `patents` inaonyesha rekodi za utafiti za umma pekee; wasiliana kila wakati na wakili wa hataza aliyeidhinishwa kabla ya kufanya maamuzi ya ukiukaji au ruhusa.

### Kitendo cha `books` kinafanya nini?

`books` hutafuta orodha za vitabu vya umma na metadata ya mtindo wa maktaba wazi kwa vichwa, waandishi, ISBN, miaka ya uchapishaji, na hakiki za ufikiaji wazi. Inabaki fupi na metadata-kwanza ndani ya mtiririko wa kazi wa ajenti.

### Je, `books` hupakua vitabu vya kielektroniki vilivyo na hakimiliki kamili?

Hapana. Inarudisha tu metadata ya bibliografia, vitambulisho, na viungo halali vya umma au vya ufikiaji wazi.

### Kitendo cha `academia` kinafanya nini?

`academia` hugundua vyuo vikuu, taasisi za utafiti (kupitia ROR), udhamini, mitihani ya kuingia, programu za kubadilishana, na majarida ya ufikiaji wazi (DOAJ/OpenAIRE). Inafaa kwa wanafunzi watarajiwa, watafiti, na wapangaji wa ruzuku wanaolinganisha programu duniani.

### Je, vyanzo vya `academia` vimethibitishwa kuwa vya umma na bila funguo?

Ndiyo. Vituo vyote chaguo-msingi vya `academia` vinategemea sajili za umma za wazi na orodha zilizochaguliwa bila kuhitaji funguo za API za kulipia.

### Kitendo cha `jobs` kinafanya nini?

`jobs` hutafuta bodi za kazi za umma za moja kwa moja kwa kutumia vichanganuzi vya ATS vya Rust salama (ikiwa ni pamoja na mipasho ya XML ya `quick-xml`, machapisho ya kazi ya JSON-LD, na orodha za bodi nyingi), vichujio bila LLM, na uchambuzi wa muhtasari wa `bs jobs --analyze`.

### `jobs` inawekaje maswali ya bodi za ATS kuwa ya haraka na yenye mipaka?

Inapakia majina ya bodi kwa uvivu kutoka orodha zilizothibitishwa na `sources/ats.toml`, inaweka kikomo cha maombi ya wakati mmoja kwa mwenyeji, na inakataa mabomu ya DTD/entity katika mipasho ya XML kama `workable.xml`.

### Je, `jobs` inatuma maombi ya kazi au kuhifadhi wasifu (resumes)?

Hapana. `jobs` ni ugunduzi wa orodha ya umma wa kusoma tu; haitumi kamwe maombi, haifungui akaunti, au kushughulikia wasifu binafsi.

### Kitendo cha `startups` kinafanya nini?

`startups` hufuatilia uzinduzi mpya wa bidhaa, saraka za umma za startups, majukwaa ya uzinduzi, na wasifu wa makampuni ya hatua za awali kwa kutumia ufafanuzi uliochaguliwa wa `sources/startup-directories.toml`.

### Je, `startups` inahitaji usajili wa hifadhidata ya kibiashara ya kulipia?

Hapana. Inauliza saraka za umma, mipasho ya uzinduzi, na vyanzo vya metadata wazi moja kwa moja bila funguo za API za lazima.

### Kitendo cha `investors` kinafanya nini?

`investors` hutafuta orodha za wawekezaji za umma, maeneo ya kuzingatia ya VC/angel, na nyaraka za umma za udhibiti ili waanzilishi waweze kutafiti ulinganifu unaofaa bila kukwaruza hifadhidata za mawasiliano ya faragha.

### Je, `investors` inafuata sheria za data za umma za kusoma tu?

Ndiyo. Inaonyesha wasifu wa makampuni uliopatikana hadharani pekee, nyaraka, na saraka, haipiti kamwe milango ya kuingia au kubahatisha anwani binafsi za barua pepe.

### Kitendo cha `sponsors` kinafanya nini?

`sponsors` hugundua wafadhili hai wa matukio, majarida, chanzo huria, na mikutano pamoja na kurasa za umma za ufadhili na orodha za wafadhili wa zamani. Inasaidia waandaaji kutambua miongozo halisi ya washirika kwa ufanisi.

### Je, `sponsors` inatuma barua pepe za uuzaji kiotomatiki?

Hapana. Ni ugunduzi wa kusoma tu; mawasiliano yoyote hufanyika nje ya Beast Search kwa kutumia mtiririko wako mwenyewe uliokaguliwa.

### Kitendo cha `maps` kinafanya nini?

`maps` hufanya ugunduzi wa maeneo ya umma ya ndani na biashara na maelezo ya eneo, kategoria, na ukaguzi wa tovuti (kama `--missing-website` kwenye CLI kwa kutambua biashara za ndani zisizo na tovuti iliyoorodheshwa).

### Je, `maps` inahitaji funguo za bili za API za ramani za kibiashara?

Hapana. Maswali chaguo-msingi ya `maps` hutumia vyanzo wazi vya umma vya kijiografia/maeneo ili ugunduzi wa ndani ufanye kazi mara moja bila funguo.

### Kitendo cha `visas` kinafanya nini?

`visas` huchukua marejeo ya mahitaji ya usafiri na visa ikipa kipaumbele kurasa rasmi za serikali (`is_official_gov_url`). Inaangazia viungo vya mamlaka vya balozi na uhamiaji mbele ya muhtasari wa blogu za sekondari.

### Je, unapaswa kutegemea `visas` pekee kabla ya kuweka nafasi ya safari ya kimataifa?

Hapana. Sheria za visa hubadilika mara kwa mara; tumia `visas` kuruka moja kwa moja kwenye lango rasmi za serikali na thibitisha kila wakati mahitaji ya mwisho ya kuingia na ubalozi au shirika la ndege lengwa.

### Kitendo cha `shop` kinafanya nini?

`shop` inalinganisha orodha za bidhaa za umma katika maeneo mbalimbali na bei zilizorekebishwa kwa sarafu, ishara za upatikanaji, na ugunduzi wa soko lililofungwa (`detect_gated_marketplace`). Pia inasaidia utafutaji maalum wa sehemu za kielektroniki kupitia vyanzo vya utafutaji vya umma.

### `shop` inashughulikiaje masoko yenye changamoto za kuzuia bot?

Badala ya kujaribu kupita ulinzi wa kuzuia bot, `detect_gated_marketplace` huashiria kurasa zilizofungwa kwa usafi na kuzingatia orodha za bidhaa zilizo wazi, zinazosomeka na mipasho ya metadata.

### Je, `shop` inaweka oda au kuhifadhi vitambulisho vya malipo?

Hapana. `shop` ni utafiti wa bei na bidhaa wa kusoma tu, haifikii kamwe mtiririko wa malipo, mikokoteni, au kadi za mkopo.

### Kitendo cha `deals` kinafanya nini?

`deals` hupata punguzo la umma, matangazo, na kushuka kwa bei huku ikichuja mashamba ya kuponi ya uaminifu wa chini kupitia `BLOCKED_COUPON_FARM_DOMAINS`. Kwenye CLI unaweza kuweka kikomo cha matokeo kwa bendera kama `--max-price`.

### Kwa nini `deals` inazuia vikoa vinavyojulikana vya mashamba ya kuponi?

Tovuti za mashamba ya kuponi hufurisha matokeo ya utafutaji na misimbo ya promo iliyokwisha muda wake au ya uongo inayopoteza tokeni za muktadha. Kuzichuja huonyesha kurasa za wauzaji zenye ishara ya juu zaidi na punguzo lililothibitishwa na jamii badala yake.

### Kitendo cha `watch` kinafanya nini?

`watch` hufuatilia mabadiliko kwenye URL zinazofuatiliwa, bei, hali za kurudi kwa bidhaa, na tofauti za kurasa za JSONPath/CSS kwa kutumia `WatchStateStore`. Kwenye CLI inasaidia misemo ya sheria nyingi; katika hali ya MCP `bs_run` inakagua hali ya ufuatiliaji kwa kusoma tu.

### `WatchStateStore` inaepukaje migongano ya uharibifu wa faili kwenye Windows?

`WatchStateStore::save()` huandika kwenye faili ya muda yenye upeo wa kipekee wa PID/mfululizo badala ya jina lisilobadilika la `.tmp` na hutumia marudio ya kubadilisha jina kwenye Windows ili masasisho ya wakati mmoja au ukaguzi wa antivirus usiharibu hali.

### Je, `watch` imezimwa chini ya `BS_POLICY_PROFILE=read-only`?

Ndiyo. Ingawa `bs_run` `watch` husoma tu hali iliyopo ya ufuatiliaji, kuweka `BS_POLICY_PROFILE=read-only` huondoa `watch`, `analytics`, na `local` kabisa kwa uwekaji wa uso mdogo zaidi.

### Kitendo cha `prospects` kinafanya nini?

`prospects` inaonyesha ishara za kimaadili za umma za makampuni ya B2B/B2C, nia ya ununuzi, na miongozo ya saraka za umma iliyofafanuliwa katika `sources/leads.toml`. Inazingatia shughuli za umma za kampuni badala ya uchoraji wasifu binafsi wa kuingilia.

### Je, `prospects` bado inasaidia bendera yake ya `--mode` ya kiwango cha kikoa?

Ndiyo. Ni bendera ya zamani ya `--mode` ya ufichuzi wa seva ya MCP pekee iliyoondolewa katika `v0.5.0`. Bendera za kiwango cha kikoa ndani ya `prospects` zinabaki zinasaidiwa na hazijaathiriwa.

### Kitendo cha `safety` kinafanya nini?

`safety` hukagua urejeshaji wa bidhaa za walaji duniani, lebo za dawa, marejeo ya bei, na arifa za usalama wa chakula katika vyanzo `26` vya umma vilivyochaguliwa vilivyosanidiwa katika `sources/safety.toml`. Imeundwa kwa ukaguzi wa haraka wa walaji, wazazi, na kufuata sheria.

### `safety` inashughulikiaje kurasa za makosa za HTML za `200 OK` zilizohifadhiwa kwenye kache?

`bs-social::safety` hulinda dhidi ya kurasa za udanganyifu za soft-404 na makosa ya HTML ya `200-OK` yaliyorudishwa na lango za serikali ili majibu yaliyovunjika yasisomeke kimakosa kama "hakuna urejeshaji uliopatikana".

### Je, `safety` inachukua nafasi ya ushauri wa matibabu au wa udhibiti?

Hapana. Inakusanya mipasho rasmi ya umma ya urejeshaji na uwekaji lebo kwa uthibitishaji wa taarifa; wasiliana na mtaalamu wa afya au taarifa rasmi ya wakala kwa maamuzi ya dharura ya usalama.

### Kitendo cha `legal` kinafanya nini?

`legal` hutafuta sheria rasmi, kanuni, na hukumu za mahakama za umma katika mamlaka `7` kwa kutumia `sources/legal.toml` (ikiwa ni pamoja na EUR-Lex SPARQL na vituo vilivyopangwa vya HUDOC JSON). Inarudisha manukuu ya moja kwa moja ya kisheria/kesi na viungo.

### Je, `legal` inatunga manukuu ya kesi au muhtasari wa kisheria?

Hapana. Kila matokeo yanatoka moja kwa moja kwenye vituo vya kisheria vya umma vilivyochukuliwa na huhifadhi URL rasmi na vitambulisho ili uweze kuthibitisha maandishi kamili kwa kujitegemea.

### Je, `legal` ni mbadala wa wakili aliyeidhinishwa?

Hapana. Tumia `legal` kwa ugunduzi wa haraka wa vyanzo vya msingi na utafutaji wa manukuu, si kama ushauri rasmi wa kisheria.

### Kitendo cha `markets` (`#53`) kilichoongezwa katika `v0.5.0` ni nini?

`markets` ni kitendo cha 53 rasmi cha `bs_run` kilichozinduliwa katika `v0.5.0`. Kinatoa utafutaji wa kusoma tu wa uchumi mkuu wa dunia, benki kuu, biashara, nyaraka za SEC, vitambulisho vya hisa, crypto/DeFi, masoko ya utabiri, na orodha za vikwazo katika nchi `48–70+` na mabara `6` kwa kutumia `sources/{finance,markets,trade}.toml`.

### Ni bendera zipi na tabia maalum za juu ambazo `markets` inashughulikia?

Kwenye CLI, `bs markets` inakubali `--country`, `--category`, `--limit`, na `--offline`. Chini yake, inashughulikia tabia halisi za juu kama vichwa vya `BNM` `Accept`, majibu ya `BCRP` `text/html`, usimbuaji wa `CBR` `windows-1251`, mizigo ya kikomo cha kasi ya HTTP-`200` ya `PortWatch`, sheria za `SEC EDGAR` User-Agent/10 req/s, na orodha za vikwazo za mtiririko (`OFAC`, `UN SC`, `UK FCDO`).

### Kwa nini kila jibu la `markets` linajumuisha kanusho?

Kwa sababu `markets` inaonyesha data za marejeo ya kifedha, uchumi mkuu, crypto, na vikwazo, inalazimisha utekelezaji wa kusoma tu na kuongeza kanusho la lazima la taarifa linalosema kuwa matokeo ni utafutaji wa data ya umma, si ushauri wa kifedha au uwekezaji.

### Kitendo cha `osint` kinafanya nini?

`osint` huendesha utafutaji tuli wa utambulisho wa umma na miundombinu katika majina ya watumiaji, vikoa, RDAP, kumbukumbu za uwazi wa cheti, DNS tuli, metadata ya BGP/ASN, picha za Wayback, na uainishaji wa IOC/hash (mifumo ya `lemmeknow`). Inabaki kuwa tuli kabisa na isiyoharibu.

### Je, `osint` inajumuisha orodha za sheria za majina ya watumiaji za wahusika wengine moja kwa moja kwenye binari?

Hapana. Seti kubwa za sheria za jamii hupakiwa kwa nguvu kama vifurushi vya runtime vya Tier-B kupitia `bs sources sync` na uthibitishaji wa SHA-256 na urejeshaji safi wa `--offline`, ikiweka binari kuu kuwa ndogo na leseni safi.

### Je, `osint` inajumuisha ugunduzi wa siri bila kuvuja siri halisi?

Ndiyo. Sheria tuli za siri zilizoongozwa na vichanganuzi vya msingi vya orodha huashiria mifumo ya vitambulisho vya bahati mbaya kwa usalama katika `redact.rs` na ripoti za usalama bila kurudia thamani ghafi za siri kwenye kumbukumbu za debug.

### Kitendo cha `vuln` kinafanya nini?

`vuln` huuliza mipasho ya udhaifu na ushauri ikiwa ni pamoja na NVD 2.0 (pamoja na usaidizi wa CVSS v4.0), CISA KEV, EPSS, OSV, GHSA, CIRCL, ENISA EUVD, `deps.dev`, na `endoflife.date`. Kwenye CLI inasaidia `--sbom-file` kuunganisha vitegemezi vya mradi dhidi ya CVE zinazojulikana.

### `vuln` hupaje kipaumbele udhaifu muhimu?

Kwa kuchanganya ukali wa CVSS na bendera za CISA KEV (zinazojulikana kunyonywa) na alama za uwezekano wa unyonyaji wa EPSS, `vuln` husaidia timu kuchuja kasoro zinazonyonywa kikamilifu mbele ya ushauri wa kinadharia wa hatari ndogo.

### Je, `vuln` inanyonya au kuchanganua kikamilifu seva lengwa?

Hapana. Ni ushauri wa kusoma tu na uwiano wa SBOM juu ya hifadhidata za umma za udhaifu.

### Kitendo cha `site_check` kinafanya nini?

`site_check` hukagua tovuti kwa njia tuli kwa vichwa vya usalama vya HTTP, maelezo ya TLS, rekodi za DoH DNS, ishara za faragha/wafuatiliaji (kwa kutumia sheria za kusafisha URL zilizohifadhiwa kwenye kache), na orodha za kuzuia vitisho za umma zilizosanidiwa katika `sources/threat_feeds.toml` (kikomo cha `16 MiB`).

### Je, `site_check` inabaki kuwa tuli na salama dhidi ya URL zisizoaminika?

Ndiyo. Kila ukaguzi wa nje hutii ulinzi wa SSRF wa `PinnedResolver`, ulinganifu wa regex wa mstari usio wa ReDoS, na kuzima ufunguaji wa uelekezaji upya inapohitajika ili malengo hasidi yasiweze kuteka kichanganuzi.

### Kitendo cha `skill_search` kinafanya nini?

`skill_search` hugundua ujuzi wa ajenti wa AI na seva za MCP katika sajili `20+` za umma na kuzikagua kwa njia tuli kwa ruhusa hatari, hati zenye shaka, au mabadiliko kabla ya usakinishaji.

### Je, `skill_search` huandika faili za pini bila kutarajiwa katika hali ya MCP?

Hapana. Katika `v0.5.0`, MCP `skill_search` inaheshimu `readOnlyHint: true` na inakataa uandishi wa diski usiotarajiwa. Malengo ya ndani (`verify_pin`, `LocalDir`, `ZipArchive`, `McpJson` kupitia `target`) pia yamefungwa kwa ukali na `allow_local_roots` na uzuiaji wa uchafuzi wa `batch`.

### Kwa nini ninapaswa kukagua ujuzi na `skill_search` kabla ya kuusakinisha?

Ujuzi wa ajenti wa wahusika wengine hutekeleza maelekezo na wakati mwingine amri za shell ndani ya mazingira yako ya uandishi wa msimbo. Ukaguzi tuli hunasa mizigo iliyofichwa, dhana pana za mfumo wa faili, na miisho ya nje isiyotarajiwa kabla haijafika kwenye IDE yako.

### Kitendo cha `local` kinafanya nini?

`local` hutafuta na kukagua faili kwenye diski kwa kutumia `grep-searcher` na `grep-regex` za Rust salama, ufahirisi wa `tantivy` `0.27`, metadata ya faili/EXIF/XMP/ICC `--props`, ugunduzi wa nakala, picha za ujazo wa nje ya mtandao, IOC `--scan`, na ukaguzi wa historia ya vipindi vya AI vya ndani (`sessions=true`).

### Kwa nini `local` imezimwa kwa chaguo-msingi katika hali ya MCP?

Kwa sababu `allow_local_roots` ni `[]` (tupu) kwa chaguo-msingi, kila ombi la MCP la `local`, ikiwa ni pamoja na `props`, `scan`, na `sessions`, hufungwa salama na `LOCAL_ROOT_DENIED` hadi mwendeshaji wa mwenyeji aruhusu wazi saraka maalum. Hata ndani ya mizizi inayoruhusiwa, njia nyeti za OS/vitambulisho na njia za kupita za Windows 8.3 hubaki zimezuiwa.

### Je, `local` inavuta BoringSSL au vitegemezi vya mtandao?

Hapana. `bs-local` inabaki kwa makusudi bila `wreq`/BoringSSL ili utafutaji wa mfumo wa faili wa ndani ubaki mdogo, wa haraka, na nje ya mtandao kabisa.

### Kitendo cha `analytics` kinafanya nini?

`analytics` hukagua hesabu za matumizi ya amri/zana za ndani, ucheleweshaji, na hali ya kuhifadhi iliyohifadhiwa katika `redb` na chumvi za kila siku zinazozungushwa na CSPRNG, `HMAC-SHA256` hashing, na TTL ya siku 90. Katika hali ya MCP `bs_run`, `analytics` ni ya kusoma tu.

### Je, `analytics` huunda faili ya hifadhidata ikiwa hakuna iliyopo?

Hapana. Ukaguzi wa kusoma tu wa `analytics` huepuka kuunda faili za `redb` wakati hazipo kwenye diski, ikiweka kontena za Docker za `--read-only` na usakinishaji mpya kuwa safi.

### Kitendo cha `status` kinafanya nini?

`status` inarudisha picha fupi ya afya ya nje ya mtandao inayolingana na `bs status --json`, ikiwa ni pamoja na toleo la binari, njia rasmi za data/kache, hali ya uthibitishaji wa vifurushi vya Tier-A/Tier-B, upatikanaji wa `redb`, na **sehemu 7 za `RuntimeAssetsStatus`** (`probe_runtime_assets_status`).

### Je, `status` hufanya maombi yoyote ya mtandao?

Hapana. `status` huendeshwa nje ya mtandao kabisa kwa wastani wa ~34 ms (`benchmarks/v0.5.0.json`) na haichapishi kamwe siri au tokeni za auth.

### Kitendo cha `help` kinafanya nini?

`help` inarudisha kadi fupi ya ugunduzi (`<350` tokeni) inayoeleza orodha ya vitendo vya `bs_run` au vigezo kamili na mfano mdogo kwa kitendo kimoja kilichoombwa.

### Kwa nini ajenti wanapaswa kuita `action="help"` badala ya kubahatisha vigezo?

Kuita `help` hugharimu tokeni chache kuliko kujaribu tena ombi lililoharibika na kunahakikisha ajenti anaona majina rasmi kamili ya vigezo, funguo za `params_json`, na vikwazo vya kusoma tu kwa binari ya sasa ya `v0.5.0`.

## 5. Usalama, SSRF, Faragha na `bs auth`

### Beast Search hulazimishaje usalama wa kumbukumbu katika workspace yote?

Kila moja ya mizizi 14 ya crate ya maktaba pamoja na `bs-cli/src/main.rs` inatangaza `#![forbid(unsafe_code)]`, ikiungwa mkono na `[workspace.lints.rust] unsafe_code = "forbid"` katika `Cargo.toml`. Hiyo huondoa UB ya viashiria ghafi ndani ya msimbo wa Beast Search yenyewe na kuweka mradi ukikagulika chini ya Edition 2024 na MSRV `1.101`.

### `trim-paths = "object"` ni nini katika wasifu wa toleo na kwa nini ni muhimu?

Beast Search hujenga binari za toleo na Rust `1.101.0` na `trim-paths = "object"` ndani ya `[profile.release]`. Kuondoa njia za saraka za ujenzi za ndani kutoka faili za vitu kunazuia majina ya watumiaji wa mwenyeji au njia kamili za workspace kuvuja kwenye binari zilizosambazwa na huboresha uwezo wa kurudia ujenzi.

### Mlinzi wa SSRF hulindaje maombi ya HTTP yanayotoka nje?

Ni itifaki za `http://` na `https://` pekee zinazokubaliwa kwa upakuaji wa nje, na `bs_core::ssrf` hukataa loopback, private, link-local, CGNAT, unique-local IPv6, IPv4-mapped IPv6, NAT64, 6to4, na masafa ya cloud metadata. Kila URL inathibitishwa kabla soketi haijafunguliwa ili rasilimali za mtandao wa ndani zisifikike hata wakati swali au ukurasa unatoa kiungo hasidi.

### Je, Beast Search inalinda dhidi ya mashambulizi ya DNS rebinding?

Ndiyo. Majibu ya DNS yanatatuliwa na kukaguliwa kabla ya muunganisho, na anwani za IP zilizothibitishwa zinafungwa moja kwa moja kwenye muunganisho wa mteja wa HTTP. Ikiwa jina la mwenyeji linachanganya anwani za umma na za faragha, ombi linakataliwa moja kwa moja badala ya kushindana na utafutaji wa pili wa DNS.

### Uelekezaji upya wa HTTP (redirects) unathibitishwaje dhidi ya SSRF?

Kila hatua ya uelekezaji upya inakatishwa na kupitishwa tena kupitia itifaki ileile, jina la mwenyeji, na ukaguzi wa IP iliyofungwa kama URL ya kwanza. Minyororo ya uelekezaji upya pia ina kikomo cha `MAX_REDIRECTS = 5`, ikisimamisha vitanzi visivyo na kikomo na kuruka mipaka kuelekea loopback au vituo vya metadata.

### Je, maeneo ya webhook katika `bs-sdk` pia yanakaguliwa kwa SSRF?

Ndiyo. `WebhookHook` huita `bs_core::ssrf::validate_url` kabla ya kuita `WebhookTransport` yake, na `bs_core::ssrf::is_public_ip` inashirikiwa katika upakuaji wa CLI/MCP na uwasilishaji wa webhook ya SDK. Hiyo inazuia arifa za ndoano zinazotoka nje kutumiwa vibaya kuchunguza huduma za ndani.

### Ni masafa yapi ya mpito ya IPv6 ambayo kichujio cha SSRF kinazuia?

Zaidi ya loopback ya kawaida (`::1`) na unique-local (`fc00::/7`), kichujio hukagua anwani za IPv4-mapped IPv6 (`::ffff:0:0/96`), NAT64 (`64:ff9b::/96`), na viambishi awali vya 6to4 (`2002::/16`). Anwani za IPv4 zilizopachikwa hutolewa na kuthibitishwa dhidi ya orodha kamili ya kuzuia ya IPv4 ili malengo ya faragha yaliyosimbwa yasiweze kupita.

### Kwa nini itifaki zisizo za HTTP kama `file://`, `gopher://`, na `data:` zinakataliwa?

Kuruhusu itifaki za kiholela kunageuza zana ya utafutaji wa wavuti au upakuaji kuwa kisomaji cha faili za ndani au msafirishaji wa itifaki. Kuzuia vipakuzi vya mtandao kuwa `http://` na `https://` pekee kunatenganisha upakuaji wa mbali kwa usafi na vitendo vya mfumo wa faili wa ndani.

### `allow_local_roots = []` inafanyaje kazi kwa chaguo-msingi?

Kwa chaguo-msingi, seva ya MCP inakuja na orodha tupu ya `allow_local_roots`, ikimaanisha kila kitendo cha MCP cha njia ya ndani kinafungwa salama na `LOCAL_ROOT_DENIED`. Hakuna chochote katika mfumo wako wa faili kinachoweza kusomwa kupitia `bs_run` hadi utakapoweka wazi saraka maalum kwenye usanidi.

### Ni vitendo vipi vya MCP vilivyofungwa na `allow_local_roots`?

Kila tawi la njia ya ndani limefungwa sawa: `local` (pamoja na `props`, `scan`, na `sessions`), `git` (`ingest`, `diagram`, `wiki`), `skill_search` (`target`, `verify_pin`), `pkg.manifest`, `colors.from_image`, na `design.lint`. Hakuna akiba iliyofichwa inayopita ukaguzi wa orodha ya kuruhusu, na `git` inaepuka kufichua oracles za upande za `.exists()` kwenye njia zilizokataliwa.

### Uzuiaji wa uchafuzi kwa kila zana katika `batch` unazuia nini?

Wakati DAG ya `batch` inachanganya upakuaji wa wavuti usioaminika na vitendo vya chini, ukaguzi wa uchafuzi kwa kila zana unazuia hoja za njia ya ndani zisizo za moja kwa moja (`manifest`, `from_image`, `verify_pin`, `local_dir`, `zip`, `mcp_json`, `lint`, `target`, `subpath`, `props`, `scan`) kupokea ingizo zilizochafuliwa. Hiyo inazuia maudhui ya wavuti yenye prompt-injection kugeukia ukaguzi wa faili za ndani ndani ya DAG ileile.

### Ni majina yapi nyeti ya faili na saraka ambayo yanakataliwa kila wakati?

Hata ndani ya saraka iliyoruhusiwa, orodha kali ya kuzuia inazuia `.git`, `.ssh`, `.env*`, na hifadhi za kawaida za vitambulisho kwa `SENSITIVE_PATH_DENIED`. Ukaguzi wa njia pia husawazisha malengo na kulinda dhidi ya vitanzi vya symlink, mitiririko mbadala ya data ya NTFS (ADS), na mabadiliko ya TOCTOU.

### Beast Search inashughulikiaje kutoroka kwa symlink kwenye Windows na Unix?

Walinzi wa njia za ndani hutatua symlinks na kuthibitisha kuwa lengo rasmi bado liko ndani ya mzizi uliosanidiwa wazi katika `allow_local_roots`. Viungo vinavyoelekeza nje ya mzizi, au minyororo inayozunguka nyuma yenyewe, vinakataliwa kabla ya kufungua maudhui ya faili.

### Je, mitiririko mbadala ya data ya NTFS (ADS) imezuiwa kwenye Windows?

Ndiyo. Wakaguzi wa njia za ndani hukataa sintaksia ya mtiririko mbadala wa data wa Windows NTFS (kama `file.txt:stream`) ili wapigaji wasiweze kusoma mitiririko iliyofichwa au kupita sheria za orodha ya kuzuia zenye msingi wa kiendelezi kwenye ujazo wa NTFS.

### Kwa nini Beast Search inajumuisha kisanduku cha mchanga cha QuickJS-NG kwa changamoto?

Kurasa fulani za wavuti za umma hurudisha changamoto nyepesi za uthibitishaji wa JavaScript kabla ya kutoa HTML. Kuendesha changamoto hizo ndani ya runtime iliyotengwa ya QuickJS-NG kunairuhusu `bs` kutatua ukaguzi unaosaidiwa kwa usafi bila kuzindua mchakato mzito wa kivinjari au kufichua kompyuta ya mwenyeji.

### Ni vikomo vipi vya rasilimali vinavyodhibiti kisanduku cha mchanga cha QuickJS-NG?

Injini iliyopachikwa ya QuickJS-NG huendeshwa na kikomo cha heap cha `16 MiB`, kikomo cha stack cha `256 KiB`, na muda mgumu wa kukatiza wa `5 s`. Haina ufikiaji wowote wa mfumo wa faili, soketi za mtandao, michakato ya watoto, au vigezo vya mazingira vya mwenyeji.

### `--wrap-untrusted` inapunguzaje hatari ya prompt injection?

Kuwasha `--wrap-untrusted` kunafunga maandishi ya wavuti yaliyopakuliwa ndani ya mipaka ya wazi ya data zisizoaminika na kunasafisha mifuatano ya kutoroka mipaka ndani ya maudhui ya mbali. Ajenti wa lugha wanaweza kutofautisha maelekezo ya zana kutoka kwa maandishi ya ukurasa wa wahusika wengine kwa uhakika zaidi.

### Je, ninapaswa kuweka `wrap_untrusted: true` ikiwa imewashwa katika usanidi wa ajenti?

Ndiyo, kuweka `wrap_untrusted: true` kama chaguo-msingi katika maombi ya `bs_run` kunapendekezwa sana kila wakati kurasa zilizopakuliwa zinapoingia kwenye dirisha la muktadha wa ajenti. Inaongeza gharama ndogo sana ya tokeni huku ikitoa ulinzi wa wazi wa kimuundo dhidi ya prompt injection isiyo ya moja kwa moja.

### Beast Search inawekeaje kikomo ufunguaji wa HTTP gzip na deflate?

Majibu ya HTTP ya mtiririko yanaweka kikomo cha ufunguaji wa gzip kuwa `64 MiB` ili mzigo mdogo uliobanwa (decompression bomb) usiweze kumaliza kumbukumbu ya mwenyeji. Wakati seva ya mbali inapozidi dari hiyo, usimbuaji husimama mara moja na kurudisha kosa lililopangwa la kikomo cha ukubwa.

### Nini inalinda `bs skill-search` inapokagua kumbukumbu za zip?

Ukaguzi wa zip hulazimisha kikomo cha ufunguaji kisichobanwa cha `16 MiB` pamoja na kukataa vikali upitiaji wa njia (`..`), njia kamili, na maingizo ya herufi ya kiendeshi cha Windows. Kumbukumbu zenye shaka hushindwa kabla ya kuandika faili zilizotolewa au kuchanganua mizigo mikubwa sana.

### Mizigo ya PNG na picha inalindwaje katika `bs colors --from-image`?

Utoaji wa rangi husoma mizigo ya picha chini ya mlinzi wa inflate wa `32 MiB` na hukagua vichwa vya zlib vya `FDICT` vilivyokatwa. Hiyo inazuia picha zilizoharibika au zilizotengenezwa kwa nia mbaya kushikilia CPU au kumbukumbu wakati wa uchambuzi wa paleti.

### Ni vikomo vipi vya ukubwa vinavyotumika wakati wa kuthibitisha na kufungua kumbukumbu za `bs update`?

Kujisasisha kunalazimisha kikomo cha `16 KiB` kwenye faili za hakikisho za `.sha256` zilizopakuliwa na kikomo cha ufunguaji cha `128 MiB` kwenye tarballs na kumbukumbu za zip za toleo. Hash zinakaguliwa kabla ya kufanya ubadilishaji wa atomiki wa binari ili masasisho yaliyoharibika au yaliyokatwa yasiwahi kuchukua nafasi ya faili yako inayofanya kazi.

### `quick-xml` inalindaje dhidi ya mashambulizi ya vyombo vya XML?

Beast Search hutumia `quick-xml` ya mtiririko ikiwa `overlapped-lists` imezimwa na inakataa wazi matamko ya `Event::DocType`, mbinu za upanuzi wa entity, na kina cha kiota zaidi ya `16`. Hiyo inalinda mipasho ya RSS/Atom, sitemaps, na orodha za XML dhidi ya upanuzi wa billion-laughs na kukwama kwa kujirudia kwa kina.

### Vifurushi 10 vya data vya Tier-A `ruzstd` vinatambulishwaje kwa usalama?

Vifurushi `10` vya Tier-A vilivyounganishwa vinasimbwa na `ruzstd` ya Rust salama (`dict_builder` imezimwa) badala ya vifungo maalum vya C. Pamoja na kikomo cha jumla cha vifurushi cha `15 MiB` (`636,640 B` halisi katika `v0.5.0`), upakiaji wa vifurushi unabaki unatabirika na salama kwa kumbukumbu.

### `jaq-core` inabakije ndani ya kisanduku cha mchanga inapokata data iliyopangwa?

Kwa sababu `jaq-core` haitoi kikomo cha asili cha mafuta ya maelekezo, Beast Search hulazimisha orodha ya kuruhusu ya AST inayopiga marufuku `while`, `until`, `repeat`, na kujirudia kusiko na kikomo. Pia huondoa kazi za I/O na kulazimisha vikomo vikali vya baiti za ingizo, hesabu/baiti za matokeo, na kina cha kujirudia.

### Je, `bs mcp --http` inahitaji uthibitishaji kwa chaguo-msingi?

Ndiyo. Kuendesha `bs mcp --http` hufunga kwenye loopback kwa chaguo-msingi na kunahitaji uthibitishaji wa Bearer isipokuwa ujiondoe wazi kwa `--no-auth`. Imeundwa kuzuia kufichua seva ya utafutaji ya ndani kwa bahati mbaya kwa wenzao wa LAN wasioaminika au hati za kivinjari za asili nyingine.

### Ni vichwa na vikomo vipi vya uimarishaji wa HTTP vinavyolinda `bs mcp --http`?

Usafiri wa HTTP MCP hukataa vichwa vya `Origin` visivyotarajiwa kwa `403`, hulazimisha orodha za kuruhusu za `Host` dhidi ya DNS rebinding, huweka kikomo cha `1 MiB` kwa maombi yanayoingia, hutumia udhibiti wa kasi, na hukata miili ya majibu ya mtiririko kwenye `2 MiB`. Matokeo makubwa sana ya zana humwagika kwa usafi kwenye faili za muda zilizotengwa zenye vidokezo vya ukataji.

### Kwa nini `bs_run` inatangazwa na `readOnlyHint: true` na `destructiveHint: false`?

Vitendo vyote `53` rasmi vinavyotolewa na `bs_run` hufanya utafutaji wa kusoma tu, utoaji, uchambuzi, au ukaguzi ulioruhusiwa wa ndani bila kubadilisha hazina za mtumiaji au hali ya mfumo. Kutangaza `readOnlyHint: true`, `destructiveHint: false`, na `idempotentHint: true` kunaruhusu wenyeji wa MCP kuidhinisha kiotomatiki mtiririko wa kusoma kwa usalama bila kutoa ruhusa za kuandika.

### Je, Beast Search hutuma telemetry, uchambuzi, au taarifa za matumizi nyumbani?

Hakuna telemetry ya mbali inayoondoka kwenye kompyuta yako kwa chaguo-msingi. Beast Search haina funguo, ni ya ndani-kwanza, na hutuma maombi ya HTTP ya nje tu kwa API za umma, mipasho, au URL zinazohitajika kutimiza amri uliyoita (au upakuaji wa hiari wa rasilimali za runtime zilizofungwa isipokuwa zimezimwa).

### Spool ya uchambuzi wa ndani na chumvi za kila siku za CSPRNG ni nini?

Matukio ya uchambuzi wa ndani yaliyorekodiwa kwenye diski yanawekwa hash kwa kutumia `daily_salts` zinazozalishwa na CSPRNG ili vitambulisho vizunguke kwa usafi na visiweze kurejeshwa kutoka ufunguo mmoja wa umma. Schema ya spool imeunganishwa na hifadhi ya `redb` ili rekodi zilizotolewa zichakatwe kwa uthabiti bila upotevu wa kimyakimya.

### Kwa nini `bs auth` ipo ikiwa Beast Search haina funguo?

Utafutaji mkuu, upakuaji, nyaraka, makala, utafutaji wa ndani, ajira, OSINT, na YouTube hufanya kazi bila funguo na bila kuingia. `bs auth` ni msaidizi wa hiari uliofungwa salama kwa watumiaji wanaochagua kutoa kitambulisho cha akaunti ya muda kwa usomaji wa mitandao ya kijamii iliyofungwa isiyo ya YouTube.

### `bs auth` inasaidia majukwaa yapi?

`bs auth` inakubali vitambulisho vitano vya majukwaa ya kusoma tu vya hiari: `x`, `instagram`, `linkedin`, `facebook`, na `tiktok`. Kupitisha jina lingine lolote kunarudisha `UNSUPPORTED_PLATFORM` na msimbo wa kutoka `2`.

### Hatari za Masharti ya Huduma (ToS) za kutumia `bs auth` ni zipi?

Uthibitishaji usio rasmi wa kusoma tu wa mitandao ya kijamii unaweza kukiuka Masharti ya Huduma ya jukwaa, kusababisha vikomo vya kasi, au kuongoza kusimamishwa kwa akaunti. Usihifadhi kamwe kidakuzi chako kikuu cha akaunti ya kibinafsi au ya kazini; tumia akaunti ya muda pekee ukiamua kujiunga, kama ilivyoandikwa katika [`docs/auth.md`](../../docs/auth.md).

### Kwa nini `bs auth set` inahitaji `--accept-tos`?

Kuhitaji `--accept-tos` huzuia uhifadhi wa bahati mbaya au wa kiotomatiki wa vitambulisho visivyo rasmi vya kijamii bila kukiri wazi hatari ya jukwaa. Kuacha bendera kunafungwa salama na `TOS_NOT_ACCEPTED` (msimbo wa kutoka `2`).

### Kwa nini siwezi kupitisha kidakuzi au tokeni yangu moja kwa moja kama hoja ya CLI?

Hoja ghafi za CLI huvuja kwenye faili za historia ya shell na orodha za michakato ya OS (`ps`, Task Manager) zinazosomeka na michakato mingine au kumbukumbu. `bs auth set` inakubali vitambulisho tu kupitia `--stdin` au `--from-env <ENV_VAR>`, na inakataa kupitisha zote mbili au kutopitisha yoyote kwa `INVALID_ARGS`.

### Ukubwa wa juu zaidi wa kitambulisho ambao `bs auth set` inakubali ni upi?

Mizigo ya vitambulisho ina kikomo cha `64 KiB`, na ingizo tupu au zenye nafasi pekee zinakataliwa. Kuzidi kikomo kunarudisha `CREDENTIAL_TOO_LARGE` (`exit_code: 2`), huku ingizo tupu ikirudisha `EMPTY_CREDENTIAL`.

### Beast Search inasimbaje faili za hiari za auth zinapotumika?

Hifadhi ya akiba iliyosimbwa (`auth.enc`) hutumia usimbaji wa `chacha20poly1305` AEAD wa Rust salama na funguo na nonces zinazozalishwa na CSPRNG. Kubadilisha ciphertext, nonces, au vitambulisho kunashindwa uthibitishaji mara moja badala ya kurudisha siri zilizoharibika kimyakimya.

### Nini hutokea wakati hakuna backend ya OS keyring inayopatikana?

`bs auth set` inafungwa salama na `KEYRING_UNAVAILABLE` (msimbo wa kutoka `2`) badala ya kudondosha vitambulisho kwenye diski kwa maandishi wazi kimyakimya. Kwenye kontena za Linux zisizo na kichwa au visanduku vya CI visivyo na huduma ya keyring inayofanya kazi, hakuna faili inayoandikwa isipokuwa ujichagulie wazi.

### Ninawezaje kuchagua kwa makusudi hifadhi ya faili ya ndani kwenye mwenyeji asiye na kichwa?

Pitisha zote mbili `--accept-tos` na `--allow-plaintext-auth-file` pamoja na `--stdin` au `--from-env`. Beast Search inazuia ruhusa kuwa za mtumiaji wa sasa pekee (POSIX `0600` au Windows `icacls` SID ACL) na inatoa onyo kubwa la hifadhi ya maandishi wazi kwenye `set` na `status`.

### Siri zinalindwaje kwenye kumbukumbu na kumbukumbu za debug?

Vitambulisho vimefungwa katika `SecretString` na `zeroize` wakati wa kuacha ili kumbukumbu ifutwe thamani zinapoisha muda. Wasaidizi wa `Debug` waliofichwa wa Rust `1.101` huonyesha siri kama `[REDACTED]` na kuacha `serde::Serialize`, kuhakikisha tokeni hazivuji kamwe kwenye kumbukumbu za `{:?}` au dumps za JSON.

### `bs auth status` inaonyesha nini kwa jukwaa lililosanidiwa?

`bs auth status` inaripoti ikiwa jukwaa limesanidiwa, `storage_mode` inayotumika, na `account_hash` iliyokatwa ya herufi 16 za lowercase hex (iliyotengwa kwa kikoa). Haichapishi, hairudii, au kuunda upya kidakuzi au tokeni ya msingi.

### `bs auth verify` inakagua nini?

`bs auth verify <platform>` inasoma metadata iliyohifadhiwa na rekodi ya backend ili kuthibitisha kuwa kitambulisho kinaweza kusimbwa au kuchukuliwa na kwamba uadilifu wake na `account_hash` vinalingana. Ikiwa uthibitishaji utashindwa, inatoka na `AUTH_VERIFICATION_FAILED` (`exit_code: 1`).

### `bs auth remove` inafutaje vitambulisho vilivyohifadhiwa?

`bs auth remove <platform>` inafuta ingizo la metadata, inasafisha nafasi ya OS keyring inapotumika, na inafanya uandishi upya wa sifuri (hadi `1 MiB`) kabla ya kuondoa faili yoyote ya kitambulisho ya ndani. Hiyo inapunguza uwezekano wa siri za zamani kubaki kwenye saraka yako ya kache.

### Je, `bs auth` inatoa API ya mtandao au kitendo cha MCP?

Hapana. `bs_run` ni ya kusoma tu na haikubali, haihifadhi, haorodheshi, au kurudisha vitambulisho ghafi kutoka `bs auth`. Usimamizi wa vitambulisho unabaki kwenye CLI ya ndani pekee ili ajenti wa AI asiweze kuiomba seva kuiba tokeni.

### `bs` inathibitishaje rasilimali za runtime za `static-embed` zilizopakuliwa?

Rasilimali za runtime zinapakuliwa ndani ya `<models_dir>/<asset>/<sha256>/<filename>` na kukaguliwa dhidi ya SHA-256 zilizofungwa kabla ya ubadilishaji wa atomiki wa kielekezi cha `current.json`. Saini za manifest zilizotengwa hutumia `ed25519-dalek` ya Rust salama (`fail-closed` wakati saini zinazohitajika zinakosekana au si halali).

### Nini hutokea ikiwa saini ya manifest ya `static-embed` imeharibika au haiaminiki?

`FailClosedVerifier` hukataa saini za `ed25519-dalek` zinazokosekana, zilizokatwa, zilizoharibika, au zisizoaminika kabla ya faili yoyote kuwa hai. Rasilimali zilizopo zilizothibitishwa zinabaki bila kuguswa, na kosa linaonekana katika `last_error` unapoendesha `bs status --json`.

### Je, ninaweza kukagua URL halisi na SHA-256 ya upakuaji wa `static-embed`?

Ndiyo. [`SECURITY.md`](../../SECURITY.md) inaorodhesha URL kamili za umma zisizo na uthibitishaji na ukubwa wa baiti kwa `model.safetensors` (baiti `30,236,760`, SHA-256 `f65d0f325faadc1e121c319e2faa41170d3fa07d8c89abd48ca5358d9a223de2`) na `vocab.txt` (baiti `219,690`). Hakuna faili inayohitaji kuingia au tokeni ya akaunti.

### `bs visas` inawalindaje watumiaji dhidi ya lango za visa za ulaghai?

`bs visas` na `bs academia visa` zinazuia rekodi za lango kuwa vikoa rasmi vya serikali vilivyothibitishwa na huacha ratiba za zamani za ada ambazo hupitwa na wakati kimyakimya. Watumiaji hufuata viungo kurudi kwenye tovuti ya mamlaka ya ubalozi au uhamiaji kila wakati.

### Je, matokeo ya `bs safety` yanachukuliwa kama ushauri wa matibabu, kisheria, au kifedha?

Hapana. Kila `SafetyReport` na uonyeshaji wa Markdown unajumuisha `SAFETY_DISCLAIMER` inayosema kuwa rekodi zinatoka moja kwa moja kwenye mipasho rasmi ya serikali na data wazi (`openFDA`, `CPSC`, `NHTSA`, `CFPB`, `DailyMed`, `Open Food Facts`, na wadhibiti wa kimataifa). Thibitisha kila wakati maamuzi muhimu na mashirika rasmi au wataalamu walioidhinishwa.

### Je, Beast Search inajumuisha ulinzi wa uchanganuzi wa siri wakati wa kukagua hazina?

Ndiyo. Ukaguzi wa hazina ya ndani na sheria za usalama hutambua mifumo ya kawaida ya vitambulisho (`ghp_`, `github_pat_`, funguo za wingu, tokeni za bearer) na kuficha thamani nyeti kabla ya kutoa muhtasari. Unganisha `bs` na vichanganuzi maalum vya siri vya CI kwa ulinzi kamili wa shirika.

### Beast Search inaepukaje kuacha faili za muda au upakuaji wa nusu nyuma?

Upakuaji hutiririka kwenye faili za muda zinazolindwa na faili ya `.fetch.lock` na hupandishwa tu kupitia ubadilishaji wa atomiki baada ya ukaguzi wa ukubwa na SHA-256 kupita. Uhamishaji uliokatizwa husafishwa kwa usalama bila kuharibu kipengee cha mwisho kizuri kinachojulikana.

### Hali ya `cargo-audit` na `cargo-deny` ya `v0.5.0` ikoje?

Grafu ya vitegemezi ya `v0.5.0` inapita `cargo-audit` na udhaifu `0` unaojulikana na `cargo deny check` na msimbo wa kutoka `0` chini ya sera ya leseni ya `AGPL-3.0-only`. Crate safi za Rust (`ruzstd`, `ed25519-dalek`, `chacha20poly1305`, `jaq-core`, `quick-xml`, `serde-sarif`) huiweka workspace bila C FFI mpya za lazima.

### Je, kuna vitegemezi vyovyote vya zamani vya C FFI vilivyoandikwa katika `deny.toml`?

Ndiyo. `deny.toml` inaandika minyororo mitatu ya zamani ya `zstd-sys` (`wreq`/`wreq-util`, `tower-http -> async-compression -> compression-codecs`, na `tantivy-sstable`). Beast Search inaongeza mizizi sifuri mipya ya lazima ya C FFI katika `v0.5.0`, na `openssl-sys` haipo kwenye grafu ya vitegemezi.

### Je, Beast Search inapita `cargo geiger` bila vitalu vya unsafe katika msimbo wa workspace?

Crate zote 14 za workspace na `bs-cli/src/main.rs` hulazimisha `#![forbid(unsafe_code)]`, zikitoa vitalu `0` vya `unsafe {` katika msimbo wa kwanza. Dhamana hiyo hukaguliwa kiotomatiki pamoja na `clippy -- -D warnings` katika kila lango la toleo.

### Ninapaswa kuripoti vipi udhaifu wa usalama katika Beast Search?

Usifungue suala la umma la GitHub. Wasilisha ripoti ya faragha kupitia GitHub Security Advisories kama ilivyoelezwa katika [`SECURITY.md`](../../SECURITY.md), ikijumuisha crate au bendera iliyoathiriwa, hatua ndogo za kurudia, `bs --version`, na OS yako.

## 6. `local_runtime`, Nje ya Mtandao na Utendaji

### `local_runtime` ni nini katika Beast Search `v0.5.0`?

`local_runtime` ni mfumo mdogo wa Rust salama katika `bs-core` unaoshughulikia ufahirisi mdogo wa kisemantiki kwenye kifaa (`static-embed`), urejeshaji wa utoaji uliopangwa wa kihisabati, uwekaji kache wa rasilimali zilizothibitishwa, na kuripoti hali kwa kusoma tu. Unachukua nafasi ya muundo wa zamani wa `local_ai` na vikomo vya wazi na ripoti za uaminifu za utayari.

### Mgawanyiko wa uaminifu wa `W05` kati ya `static-embed` na `compact-extract` ni upi?

Wakati wa tathmini ya `W05`, `static-embed` ilipita malengo yake ya manufaa na ukubwa na inasafirishwa kama rasilimali ya hiari ya ufahirisi wa kisemantiki kwenye kifaa (`~29 MiB` kwenye diski, `~3.7 MiB` ikiwa imebanwa kwenye kumbukumbu). `compact-extract` ya neva ilipata uamuzi wa uaminifu wa `NO-GO` (`compact_extract_ready: false`), kwa hivyo utoaji uliopangwa hutumia vichanganuzi vya kasi vya Rust salama bila kupakua modeli yoyote ya neva.

### Kwa nini `compact_extract_ready` ni `false` kila wakati katika `v0.5.0`?

Sehemu hii inabaki katika `schema/runtime_assets_status_v050.json` kwa uoanifu wa schema, na inaripoti `false` (`disabled_no_go_deterministic_fallback`) kwa sababu hakuna uzani wa modeli ya neva ya utoaji unaosafirishwa au kupakuliwa. Badala ya kusafirisha kizibo dhaifu au kinachopotosha, `bs` inaendesha moja kwa moja vichanganuzi vya `JSON-LD`, hydration, majedwali, msongamano wa DOM, na nyaraka.

### Urejeshaji wa utoaji wa kihisabati una kasi gani ukilinganishwa na kupakia modeli?

Utoaji wa kihisabati hukamilika chini ya `1 ms` kwenye kurasa za kawaida bila kupakua modeli, bila ucheleweshaji wa kuwasha, na bila kuhitaji GPU. Unatoa vichwa, hadi ukweli muhimu `8`, hadi mistari `8` ya nambari, na hadi URL `16` za HTTP(S) zisizo na nakala ndani ya mipaka ya data zisizoaminika.

### Upakuaji wa `static-embed` una ukubwa gani kwenye diski na kwenye kumbukumbu?

Faili zilizofungwa za `model.safetensors` (baiti `30,236,760` / `28.84 MiB`) na `vocab.txt` (baiti `219,690` / `214.5 KiB`) huchukua takriban `29 MiB` kwenye diski katika saraka ya kache ya OS. Wakati wa utekelezaji, Beast Search hufungasha jedwali la kisemantiki kuwa takriban `3.7 MiB` kwenye kumbukumbu (`EMBED_DIM = 256`, baiti `130` kwa kila ingizo lenye kipimo cha nusu usahihi).

### Je, `static-embed` hufanya maombi yoyote ya API ya wingu wakati wa embedding au ufahirisi?

Hapana. Mara ikipakuliwa na kuthibitishwa kwa SHA-256 ndani ya kompyuta (au inaporejea nje ya mtandao), kila utafutaji wa embedding na hesabu ya cosine similarity hufanyika kabisa kwenye kifaa ndani ya Rust salama. Hakuna maandishi ya waraka au tokeni za swali zinazoondoka kwenye kompyuta yako kwa uzalishaji wa embedding.

### Nini hutokea wakati rasilimali za `static-embed` hazijapakuliwa bado?

Beast Search inashuka kwa usafi hadi kwenye jedwali lake la ndani la embedding la akiba (`DEFAULT_FALLBACK_VOCAB = 4096`). Utafutaji, utoaji, na ufahirisi wa ndani vinaendelea kufanya kazi nje ya mtandao bila kuanguka au kukwama kwenye upakuaji wa mtandao.

### Ni vikomo vipi vikali vya utekelezaji vinavyolinda `local_runtime` dhidi ya matumizi mabaya?

`local_runtime` hulazimisha vizuizi vitatu vya muda wa kukusanya: `MAX_CONTEXT_TOKENS = 2048`, `INFERENCE_TIMEOUT_MS = 5000` (kikomo cha sekunde `5`), na `MAX_CONCURRENT_INFERENCES = 2` kupitia semaphore ya mchakato mzima. Kuzidi vikomo hivyo kunarudisha lahaja wazi za `LocalRuntimeError` badala ya kukwama au kumaliza kumbukumbu.

### Ninawezaje kutatua saraka ya kache ambapo rasilimali za runtime zinaishi?

Kipaumbele kimeunganishwa kwa ukali katika majukwaa yote: `$BS_CACHE_DIR/models`, kisha `$XDG_CACHE_HOME/beast-search/models`, kisha `%LOCALAPPDATA%\beast-search\models` kwenye Windows, `~/Library/Caches/beast-search/models` kwenye macOS, na `~/.cache/beast-search/models` kwenye Linux. Kuendesha `bs status --json` kunachapisha `cache_dir` halisi iliyotatuliwa bila kuunda saraka yoyote.

### Je, `bs status --json` ni salama kuendeshwa katika mazingira ya kusoma tu?

Ndiyo. `bs status --json` hufanya uchunguzi wa kusoma tu wa saraka ya kache iliyotatuliwa na haiundi au kubadilisha faili yoyote. Inarudisha sehemu zote 7 zinazolingana na `schema/runtime_assets_status_v050.json`: `ready`, `version`, `bytes`, `cache_dir`, `compact_extract_ready`, `static_embed_ready`, na `last_error`.

### Nini huzima upakuaji wa kiotomatiki wa rasilimali ya `static-embed`?

Upakuaji unarukwa kiotomatiki kila wakati unapitisha `--no-fetch-runtime` au `--offline`, au kuweka `BS_OFFLINE=1` au kigezo cha mazingira cha `CI` (kama `CI=1` au `CI=true`). Kwenye `--quiet`, `--json`, `CI`, au stderr isiyo ya TTY, arifa za maendeleo ya upakuaji pia hufichwa ili stdout iliyopangwa ibaki safi.

### `bs` hufanyaje kazi katika mitandao iliyotengwa kabisa au nje ya mtandao?

Ukiwa na `--offline` au `BS_OFFLINE=1`, Beast Search haifanyi upakuaji wowote wa mbali kwa rasilimali za runtime au API za utafutaji mtandaoni. Bado unaweza kuendesha `bs status --json`, utafutaji wa `bs local` wa maandishi kamili/regex/EXIF/trigram, uchambuzi wa hazina wa `bs git`, `bs extract` kwenye ingizo za ndani, na kuuliza vifurushi `10` vya data vya Tier-A (`636,640 B`).

### Vifurushi `10` vya data vya Tier-A vilivyounganishwa ni vipi na kwa nini ni vidogo sana?

Vifurushi vya Tier-A vinajumuisha orodha za data wazi zilizochaguliwa (`CC0-1.0` au `Unlicense` pekee) zilizobanwa na `ruzstd` ya Rust salama moja kwa moja ndani ya hazina na bomba la ujenzi. Katika vifurushi vyote `10`, ukubwa wao wa pamoja uliobanwa ni `636,640 B`, `4.05%` tu ya bajeti kali ya `15,728,640 B` (`15 MiB`).

### Je, michakato miwili ya `bs` inaweza kushiriki kache moja ya rasilimali za runtime kwa usalama?

Ndiyo. Upakuaji wa rasilimali hupata faili ya `.fetch.lock` kabla ya kutiririka kwenye njia ya muda ya maandalizi, kuthibitisha SHA-256, na kusasisha `current.json` kwa ubadilishaji wa jina wa atomiki. Wapigaji wa wakati mmoja ama husubiri kidogo au husoma picha ya mwisho iliyothibitishwa ya `current.json` bila kuona faili zilizoandikwa nusu.

### Je, `static-embed` inahitaji GPU, CUDA, ROCm, au NPU?

Hapana. `static-embed` hutumia hesabu za CPU za Rust salama (`EMBED_DIM = 256`) bila viendeshaji vya GPU, vifaa vya CUDA, au runtime za ML za asili zinazobadilika. Inafanya kazi sawa kwenye kompyuta mpakato, kontena ndogo, wakimbiaji wa CI, na vituo vya kazi vya wasanidi.

### Kuna tofauti gani kati ya `DEFAULT_ASSET_MAX_BYTES` na `DEFAULT_MANIFEST_MAX_BYTES`?

`DEFAULT_ASSET_MAX_BYTES` huweka kikomo cha `64 MiB` kwa faili moja ya rasilimali ya runtime iliyopakuliwa, huku `DEFAULT_MANIFEST_MAX_BYTES` ikiweka kikomo cha `256 KiB` kwa metadata ya manifest ya JSON. Vikomo vyote viwili huzuia mwisho uliosanidiwa vibaya au hasidi kujaza nafasi ya diski.

### Ukubwa wa binari ya toleo uliorekodiwa wa `bs` `v0.5.0` ni upi?

Katika picha ya kabla ya PGO ya `benchmarks/v0.5.0.json`, `target/release/bs.exe` ilipima `30.98 MiB` (baiti `32,488,960`), iliyojengwa na `opt-level = 3`, `lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, na `trim-paths = "object"`. Picha ya mwisho ya toleo la LLVM PGO `v0.5.0` inasasisha nambari hiyo moja kwa moja katika [`BENCHMARKS.md`](../../BENCHMARKS.md).

### Kuanza baridi (cold start) kwa `bs --version` na `bs status --json` kuna kasi gani?

Katika picha ya Windows 11 ya kabla ya PGO (`n = 15`), `bs --version` ilikuwa na wastani wa `33.57 ms` (`MAD 2.52 ms`, mean `38.46 ms`, p95 `57.19 ms`), na `bs status --json` ilikuwa na wastani wa `33.76 ms` (`MAD 1.75 ms`, mean `34.59 ms`, p95 `40.17 ms`). Kwa sababu `bs` ni binari moja ya asili ya Rust, hakuna adhabu ya kuanza mkalimani.

### Ucheleweshaji na matumizi ya RSS ya MCP `bs_run` ni yapi?

Katika maombi `200` ya nje ya mtandao ya `bs_run` (`MCP 2025-11-25`) kwenye picha iliyorekodiwa, `bs_run` ilikuwa na wastani wa `0.19 ms` `p50` na `0.27 ms` `p95` na makosa `0`. Kilele cha RSS kilikua kidogo tu kutoka `10.86 MiB` baada ya kuanzisha na `11.05 MiB` baada ya `tools/list` hadi `11.83 MiB` (baiti `12,402,688` kilele).

### Je, Beast Search inavuja kumbukumbu wakati wa vipindi virefu vya MCP?

Katika jaribio la RSS soak la maombi `1,000` lililorekodiwa, kumbukumbu ilitulizwa kwenye `18.59 MiB` na mabadiliko ya `-1.14%` katika jaribio lote, ikikaa ndani sana ya lango la mabadiliko la `< 5%`. Kache zenye mipaka, faili za kumwaga majibu makubwa sana, na vikomo vikali vya wakati mmoja huzuia ukuaji usio na kikomo wa heap.

### `#[optimize(size)]` na `#[optimize(speed)]` za Rust `1.101.0` zinasaidiaje utendaji?

Uchanganuzi moto, usawazishaji wa URL, upangaji wa BM25F/RRF/SimHash, na vitanzi vya utafutaji wa ndani vina alama ya `#[optimize(speed)]` ili kupa kipaumbele kasi. Skrini baridi za msaada wa CLI, orodha tuli, na wasaidizi wa umbizo la TUI hutumia `#[optimize(size)]` ili njia baridi zisijaze kache za maelekezo au ukubwa wa binari.

### Jukumu la LLVM PGO na fat LTO katika ujenzi wa toleo la `v0.5.0` ni lipi?

Matoleo ya uzalishaji huchanganya `[profile.release]` (`lto = "fat"`, `codegen-units = 1`, `panic = "abort"`, `strip = "symbols"`, `trim-paths = "object"`) na uboreshaji unaoongozwa na wasifu (`-Cprofile-generate` → mizigo ya kazi ya uwakilishi → `llvm-profdata merge` → `-Cprofile-use`). PGO inaboresha mpangilio wa matawi kwenye njia moto za utoaji, upangaji, na usambazaji wa MCP bila kuongeza vitegemezi vya runtime.

### Kwa nini kuna wasifu tofauti wa `[profile.ci-release]` katika `Cargo.toml`?

`[profile.ci-release]` hurithi `[profile.release]` lakini hubadilisha kwenda `lto = "thin"` na `codegen-units = 16`. Hiyo huweka muda wa ujenzi wa PR na CI kuwa wa haraka huku ikiweka ujenzi kamili wa fat-LTO single-codegen-unit kwa binari za mwisho za toleo.

### `bs local` inakaaje kuwa ya haraka katika misingi mikubwa ya msimbo na hazina za maelezo?

`bs local` hutiririsha ulinganifu kupitia `grep-searcher` na `grep-regex` na uharakishaji wa hiari wa trigram posting na bendera kali za kichujio (`--ext`, `--min-size`, `--max-size`, `--mime`). Kwa sababu `bs-local` inabaki bila vitegemezi vizito vya HTTP/BoringSSL, utafutaji wa ndani unabaki mwepesi na wenye majibu ya haraka.

### `bs_run` inawekaje gharama ya tokeni za MCP ikiwa chini?

Kutoa zana moja tu ya `bs_run` badala ya kadhaa ya schema tofauti za zana za MCP kunahifadhi gharama ya awali ya prompt ya mwenyeji kuwa ndogo katika kila zamu. Pamoja na `text_only: true`, `budget_tokens`, na muhtasari mfupi wa umwagaji, ajenti wanaweza kuendesha DAG za utafiti wa hatua nyingi bila kulipua bajeti za muktadha.

### Nini hutokea wakati jibu linapozidi bajeti ya matokeo au tokeni iliyosanidiwa?

Badala ya kukata upofu katikati ya muundo au kutupa megabaiti kwenye muktadha wa ajenti, Beast Search hufungasha matokeo yaliyopangwa ili yatoshe `budget_tokens` na kuandika mizigo mikubwa sana kwenye faili za umwagaji zilizotengwa pamoja na kidokezo wazi cha ukataji na njia ya kufuatilia.

### Je, `bs` hufanya OCR au uchambuzi wa picha (Vision) kwenye PDF zilizoskaniwa?

Hapana. `v0.5.0` haisafirishi modeli za OCR au Vision. Wakati `pdf_oxide` inapokutana na ukurasa wa PDF, `bs` hutambua kurasa zilizoskaniwa dhidi ya zile zenye maandishi kwa uaminifu ili wapigaji wajue wakati maandishi yaliyopachikwa yanapatikana dhidi ya wakati ukurasa una picha tu.

### Beast Search inaepukaje kuanzisha kivinjari kisicho na kichwa kwa kila upakuaji?

Nyaraka nyingi za kisasa, blogu, makala, na API hurudisha HTML, JSON-LD, hydration blobs, au RSS inayoweza kutumika moja kwa moja kupitia HTTP. Kwa kuchanganya alama ya vidole ya TLS ya `wreq`, utoaji wa `dom_smoothie`/CETD, na kisuluhishi cha changamoto cha QuickJS-NG, `bs` huepuka gharama kubwa ya RAM na uanzishaji wa michakato ya Chromium kwa usomaji wa kawaida.

### Ni lini ninapaswa kusafisha au kuhamisha `BS_CACHE_DIR`?

Weka `BS_CACHE_DIR` ikiwa unataka wakimbiaji wa CI, kontena, au wenyeji wa watumiaji wengi washiriki ujazo wa kache wa kudumu kati ya maombi. Ili kurudisha nafasi ya diski, simamisha michakato ya `bs` inayoendeshwa na uondoe saraka ndogo ya `models/`; `bs` itarejea salama kwenye hali ya nje ya mtandao au kupakua tena rasilimali zilizothibitishwa kwenye uendeshaji ujao wa mtandaoni.

### Je, `bs status --json` inathibitisha kila baiti ya `static-embed` katika kila ombi?

Hapana, `bs status --json` imeundwa kuwa ya haraka (`~33.76 ms` wastani) na ya kusoma tu, kwa hivyo hufanya uchunguzi wa metadata ya saraka wenye kina kidogo (`STATUS_SCAN_MAX_DEPTH = 4`) na hukagua usomaji wa manifest ya `current.json`. Uthibitishaji kamili wa SHA-256 hufanyika wakati wa kupakua/kupandisha na kabla ya kuwasha saraka mpya ya rasilimali.

## 7. Ulinganisho na Mbadala

<!-- sanitize:comparison-start -->

### Beast Search inalinganishwaje na Tavily kwa utafutaji wa ajenti wa AI?

Tavily ni API ya kibiashara ya utafutaji inayopangishwa ambayo inahitaji ufunguo wa API, usimamizi wa kikomo cha kila mwezi, na kutuma kila swali kupitia kituo cha SaaS cha wahusika wengine. Beast Search huendeshwa ndani ya kompyuta kama binari moja ya Rust bila funguo inayofunika utafutaji wa wavuti, utoaji, nyaraka, makala, OSINT, faili za ndani, na vitendo 53 vya MCP bila bili kwa kila swali. Chagua Tavily ikiwa unataka kituo cha wingu kinachosimamiwa kikamilifu bila binari ya ndani; chagua `bs` unapotaka faragha bila funguo, utafutaji wa ndani nje ya mtandao, na utoaji uliopangwa.

### Beast Search inalinganishwaje na Exa kwa utafutaji wa kisemantiki wa wavuti?

Exa inajikita kwenye embeddings za neva zinazopangishwa na utafutaji wa ufanano juu ya fahirisi ya wavuti ya wingu ya kibiashara, ikilipishwa kwa kila ombi la API. Beast Search inaunganisha utafutaji wa wavuti wa umma wa injini nyingi na ufahirisi wa kisemantiki wa ndani wa `static-embed`, upangaji wa BM25F/RRF, na vikoa vya kina (makala, hataza, sheria, ajira, usalama) bila kuhitaji ufunguo wa API. Tumia Exa unapohitaji hasa fahirisi yake ya wingu; tumia `bs` kama zana yako kuu ya kila siku bila funguo.

### Beast Search inalinganishwaje na Brave Search API?

Brave Search API inatoa fahirisi huru ya utafutaji inayopangishwa yenye kiwango cha bure ambacho bado kinahitaji kusajili akaunti na kudhibiti ufunguo wa API. Beast Search hufanya kazi mara moja bila usajili, bila kubadilisha funguo, na inaongeza utoaji, kutambaa, RSS, uchambuzi wa git, ukaguzi wa vifurushi, na utafutaji wa ndani katika binari moja.

### Beast Search inalinganishwaje na Serper au SerpAPI?

Serper na SerpAPI husambaza matokeo ya injini za utafutaji za kibiashara kama JSON nyuma ya mipango ya mikopo ya kulipia. Beast Search haihitaji mikopo au funguo za API na inaunganisha matokeo ya utafutaji na utoaji kamili wa kurasa, uchanganuzi wa `JSON-LD`, utoaji wa maandishi ya PDF, na uendeshaji wa DAG ya `batch` ya hatua 32 katika ombi moja la `bs_run` MCP.

### Beast Search inalinganishwaje na Perplexity API?

Perplexity API inauza majibu yaliyounganishwa na LLM zinazopangishwa kwenye wingu, ikileta ada za tokeni na kufunga utafutaji kwa mtoa modeli mmoja. Beast Search kwa makusudi inarudisha ushahidi ghafi, wenye msingi, wenye manukuu, na uliowekwa mipaka ya data zisizoaminika ili ajenti au LLM *yako mwenyewe* ifanye usanisi bila malipo mara mbili na bila kufungwa kwa muuzaji.

### Beast Search inalinganishwaje na Firecrawl kwa ukwaruzaji wa wavuti na utoaji wa Markdown?

Firecrawl ni jukwaa la kutambaa linalopangishwa/linaloweza kujipangisha ambalo hutegemea miundombinu ya wingu au makundi ya vivinjari visivyo na kichwa na funguo za API kwa matumizi yanayosimamiwa. Beast Search ni binari moja nyepesi ya Rust (`~31 MiB`, `#![forbid(unsafe_code)]`) yenye ufungaji wa SSRF/DNS uliojengwa ndani, usafishaji wa `dom_smoothie`, utoaji wa PDF wa `pdf_oxide`, na ushughulikiaji wa changamoto wa QuickJS-NG, bila stack ya Docker au kundi la Chromium. Kwa programu za SPA za JavaScript nzito zinazohitaji mwingiliano kamili wa kivinjari, unganisha `bs` na zana maalum ya kivinjari.

### Beast Search inalinganishwaje na Jina Reader?

Jina Reader hugeuza URL kuwa Markdown kupitia kituo cha wakala cha HTTP kinachopangishwa (`r.jina.ai`), ikimaanisha seva za nje huona kila URL unayopakua na vikomo vya kasi hutumika bila ufunguo wa kulipia. Beast Search hutoa Markdown, majedwali, tanbihi, hydration JSON, na PDF moja kwa moja kutoka kwa mwenyeji wako na ufungaji wa SSRF, kache ya ndani, na bila kumbukumbu za wakala wa nje.

### Beast Search inalinganishwaje na Crawl4AI?

Crawl4AI ni mfumo wa Python uliojengwa kuzunguka Playwright/Chromium kwa kutambaa kwa nguvu kwa kivinjari na ndoano za utoaji zinazosaidiwa na LLM. Beast Search inalenga urahisi wa papo hapo wa CLI/MCP bila mazingira ya Python, bila usakinishaji wa Chromium, kuanza baridi kwa `~34 ms`, na kilele cha RSS cha MCP cha `~12 MiB`. Tumia Crawl4AI wakati tayari unadumisha bomba la Playwright kwa mtiririko mgumu wa DOM.

### Beast Search inalinganishwaje na Scrapy?

Scrapy ni mfumo uliokomaa wa buibui wa Python ulioundwa kwa kuandika crawlers maalum za muda mrefu za miradi na mabomba ya Twisted. Beast Search ni zana ya ajenti na CLI iliyo tayari kuendeshwa ambapo kazi za kawaida za utafutaji, kutambaa, sitemap, RSS, utoaji, na utafiti wa wima hufanya kazi mara moja kwa amri moja au kitendo cha MCP.

### Beast Search inalinganishwaje na SearXNG?

SearXNG ni injini ya utafutaji wa meta ya Python inayojipangisha na UI ya wavuti ambayo kwa kawaida huendeshwa ndani ya Docker na kache ya hiari ya Redis. Beast Search inakupa utafutaji wa injini nyingi bila funguo moja kwa moja kutoka binari moja bila kusimamia kontena za Docker, usanidi wa injini za YAML, au huduma ya wavuti ya ndani, pamoja na kuongeza `bs extract`, `bs local`, `bs git`, `bs research`, na `bs_run` MCP.

### Beast Search inalinganishwaje na seva za MCP za DuckDuckGo pekee?

Vifuniko vya MCP vya injini moja ya DuckDuckGo huvunjika kila wakati vikomo vya kasi vinapofikiwa na havitoi utoaji, uchanganuzi wa PDF, utafutaji wa ndani, au vikoa vya wima. Beast Search hukusanya injini nyingi bila funguo na uondoaji wa nakala wa RRF, vivunja mzunguko, uelekezaji wa akiba, na vitendo 53 rasmi ndani ya zana moja ya kusoma tu ya `bs_run`.

### Beast Search inalinganishwaje na Playwright MCP au Puppeteer MCP?

Playwright MCP na Puppeteer MCP huanzisha vivinjari kamili kwa kubofya, kujaza fomu, picha za skrini, na majaribio ya UI, vikitumia mamia ya megabaiti za RAM kwa kila kipindi. Beast Search ni nyepesi na ya haraka zaidi kwa kusoma, kutafuta, kutoa, na kutafiti maudhui. Tumia MCP za kivinjari tu unapohitaji kweli mibofyo shirikishi, kuingia, au picha za skrini; unganisha na `bs` kwa kila kitu kingine.

### Beast Search inalinganishwaje na Context7 kwa nyaraka za maktaba?

Context7 inajikita kwenye kutoa vijisehemu vya nyaraka za maktaba vilivyohifadhiwa tayari kupitia API/seva ya MCP. `bs docs` ya Beast Search hupakua nyaraka rasmi za moja kwa moja, sajili za vifurushi, vipimo vya Markdown `llms.txt`, na metadata ya hazina moja kwa moja bila ufunguo wa API wa lazima, ikiweka utafutaji wa nyaraka kuwa wa ndani na wa sasa katika mifumo yote.

### Beast Search inalinganishwaje na ripgrep (`rg`) kwa utafutaji wa ndani?

`rg` ni kiwango cha dhahabu cha utafutaji wa regex wa kasi ya juu kwenye terminal, na Beast Search kwa kweli hujenga utafutaji wake wa maandishi/regex wa ndani kwenye crate zilezile za Rust za `grep-searcher` na `grep-regex`. `bs local` inaongeza matokeo ya JSON rafiki kwa ajenti, vichujio vya metadata (`--ext`, `--min-size`, `--max-size`, `--mime`), `--props` ya EXIF/XMP/ICC, picha za ujazo wa nje ya mtandao, na ufungaji wa MCP wa `allow_local_roots`.

### Beast Search inalinganishwaje na `fd` au `fselect`?

`fd` ni bora kwa kupata majina ya faili haraka kwa maingiliano, na `fselect` huleta vigezo vya mtindo wa SQL kwa maswali ya mfumo wa faili. `bs local` inajumuisha uchujaji uliopangwa wa sifa za faili ndani ya kiolesura kilekile cha CLI na `bs_run` MCP pamoja na utafutaji wa maudhui, utafutaji wa trigram, na utoaji wa nyaraka.

### Beast Search inalinganishwaje na `jq` kwa ukataji wa JSON?

`jq` ni kichakataji cha JSON cha mstari wa amri cha C kinachopatikana kila mahali. Beast Search inapachika `jaq-core`/`jaq-std`/`jaq-json` ya Rust salama moja kwa moja ndani ya `bs extract` pamoja na kisanduku cha mchanga cha orodha kali ya AST ili uchujaji uliopangwa ufanye kazi sawa katika majukwaa yote bila kuita binari za nje au kuhatarisha vitanzi visivyo na kikomo.

### Beast Search inalinganishwaje na `curl` + `html2text`?

Kupitisha `curl` kwenye `html2text` hakuna ufungaji wa SSRF/DNS, wasifu wa alama za vidole za TLS, uthibitishaji upya wa uelekezaji upya, vikomo vya ufunguaji, ushughulikiaji wa changamoto wa QuickJS-NG, utoaji wa `JSON-LD`/hydration, au mipaka ya prompt-injection. Beast Search inafunga ulinzi na vichanganuzi vyote hivyo katika amri moja inayotabirika.

### Beast Search inalinganishwaje na yt-dlp kwa YouTube?

`yt-dlp` ni zana ya nguvu isiyo na kifani ya kupakua mitiririko ya video/sauti na kusaidia mamia ya tovuti za vyombo vya habari kupitia Python na ffmpeg. Beast Search inajikita kikamilifu kwenye metadata nyepesi bila funguo, utafutaji, na upatikanaji wa manukuu/nakala unaofaa kwa utafiti wa haraka wa ajenti bila kupakua gigabaiti za faili za video.

### Beast Search inalinganishwaje na gh CLI kwa utafiti wa GitHub?

`gh` CLI ya GitHub ni muhimu kwa mtiririko wa kazi wa hazina ulioidhinishwa kama kufungua PR, kukagua tofauti, kuunganisha, na kusimamia matoleo. Beast Search ni ya kusoma tu (`bs git`, `bs dev`) na hushughulikia ugunduzi usioidhinishwa, uchambuzi wa git wa ndani (`--since`/`--author`/`--path`), wiki/michoro ya hazina, na ulinganisho wa vifurushi vya mifumo mingi. Hifadhi `gh` kwa mabadiliko; tumia `bs` kwa utafiti wa kusoma tu.

### Beast Search inalinganishwaje na Trivy kwa ukaguzi wa usalama na SBOM?

Trivy ni kichanganuzi kamili cha Go cha udhaifu, picha za kontena, IaC, na SBOM kilichojengwa kwa mabomba kamili ya CI ya DevSecOps. `bs osint` na `bs pkg` za Beast Search huchukua mifumo ya kusoma tu ya CycloneDX/SPDX na utafutaji wa ushauri kwa muktadha wa haraka wa msanidi/ajenti bila kudai kuchukua nafasi ya kichanganuzi maalum cha kontena au IaC kama Trivy.

### Beast Search inalinganishwaje na detect-secrets au gitleaks?

Vichanganuzi maalum vya siri kama `detect-secrets` na `gitleaks` vinapaswa kubaki milango yako ya mamlaka ya pre-commit na CI ya kuzuia vitambulisho vilivyovuja. Beast Search inajumuisha ukaguzi mwepesi wa mifumo ya siri/IOC kwa ukaguzi wa kusoma tu na usafi wa ufichaji ndani ya matokeo ya ajenti.

### Beast Search inalinganishwaje na hifadhidata za kitaaluma za kulipia kama Scopus au Web of Science?

Scopus na Web of Science zinahitaji usajili wa kitaasisi wa gharama kubwa. `bs papers` na `bs academia` za Beast Search huuliza API za kielimu zilizo wazi (`OpenAlex`, `Semantic Scholar`, `Crossref`, `arXiv`, na zaidi) bila funguo za API, zikitoa manukuu, DOI, muhtasari, na viungo vya ufikiaji wazi kwa mtafiti au ajenti yeyote.

### Beast Search inalinganishwaje na hifadhidata za hataza za kulipia?

Majukwaa ya hataza ya kibiashara hutoa uchambuzi wa kina wa mtiririko wa kisheria nyuma ya viti vya kila mwaka vya gharama kubwa. Beast Search inatoa utafutaji wa hataza za umma bila funguo na upatikanaji kwa ugunduzi wa haraka wa sanaa ya awali na uchambuzi wa fasihi ya kiufundi, ikikamilisha zana rasmi za wakili wa hataza.

### Beast Search inalinganishwaje na mifumo ya kibiashara ya SEO kama Ahrefs au Semrush?

Ahrefs na Semrush zinadumisha grafu kubwa za viungo vya nyuma vya kibiashara na vifuatiliaji vya nafasi vya kihistoria kwa bei ya kampuni. `bs audit` ya Beast Search inajikita kwenye ukaguzi wa haraka, wa ndani, wa kiufundi wa SEO/AEO/GEO kwenye ukurasa, Schema.org, ufikiaji, na vichwa moja kwa moja dhidi ya kurasa za moja kwa moja bila ada za usajili.

### Beast Search inalinganishwaje na zana za kibiashara za kutafuta wateja wa B2B kama Apollo au ZoomInfo?

Apollo na ZoomInfo zinauza hifadhidata za mawasiliano za usajili zilizoongezwa rekodi za simu/barua pepe za kibiashara. `bs prospects` na `bs startups` za Beast Search zinategemea tu ishara za wavuti za umma, sajili wazi, na mipasho rasmi bila udalali wa data uliofichwa.

### Beast Search inalinganishwaje na wakusanyaji wa bodi za kazi wa kulipia?

API za kazi za kulipia hutoza kwa kiti au kwa maelfu ya orodha huku mara nyingi zikichelewa nyuma ya kurasa za kazi za kampuni. `bs jobs` ya Beast Search inasoma vituo vya ATS vya umma na mipasho ya RSS moja kwa moja kwa kutumia orodha zilizochaguliwa za slugs, ikitoa orodha mpya bila gharama ya API.

### Beast Search inalinganishwaje na zana ya utafutaji wa wavuti iliyojengwa ndani ya OpenAI?

Zana ya utafutaji wa wavuti iliyojengwa ndani ya OpenAI inaendeshwa ndani ya API inayopangishwa ya OpenAI pekee, inaleta ada kwa kila ombi la zana, na haitoi utafutaji wa faili za ndani, ukaguzi wa git, au API za wima. Beast Search inafanya kazi katika wenyeji 12+ wa IDE na ajenti, inaweka utafutaji wa ndani na utoaji kwenye kifaa, na inafanya kazi na mtoa modeli yeyote unayemchagua.

### Beast Search inalinganishwaje na upakuaji/utafutaji wa wavuti wa asili wa Anthropic?

Zana za utafutaji na upakuaji zinazopangishwa za Anthropic zimeunganishwa sana na vipindi vya Claude API na zinaendeshwa kwenye seva za Anthropic. Beast Search inaunganisha kwenye Claude Code, Cursor, Codex, Gemini CLI, OpenCode, Windsurf, na zaidi kupitia MCP ya kawaida (`bs_run`) yenye ufunikaji uliounganishwa wa vitendo 53, ufungaji wa SSRF, na uwezo wa nje ya mtandao.

### Beast Search inalinganishwaje na msingi wa Gemini na Google Search?

Msingi wa Gemini unafunga utafutaji kwa karibu kwenye kituo cha wingu cha Google na kiwango cha malipo. Beast Search inakupa utafutaji, utoaji, na utafiti usioegemea muuzaji na bila funguo ambao unazalisha vizalia vya JSON/Markdown vinavyorudiwa katika IDE, CLI, au mkimbiaji yeyote wa CI.

### Beast Search inalinganishwaje na programu-jalizi za wavuti za Mistral au DeepSeek?

Programu-jalizi maalum kwa mtoa huduma hufunga safu yako ya zana kwenye mfumo ikolojia wa muuzaji mmoja na mara chache hazifuniki utafutaji wa mfumo wa faili wa ndani, `bs papers`, `bs jobs`, `bs safety`, au utekelezaji wa DAG ya `batch`. Beast Search inafanya kazi kama msingi wa utafiti unaobebeka katika modeli yoyote ya ndani au ya wingu unayoendesha leo.

### Beast Search inalinganishwaje na API za embedding za Qwen, Cohere, au Voyage?

API za embedding za wingu kama Cohere au Voyage hutoza kwa tokeni na kutuma maelezo au msimbo wa faragha kupitia intaneti. Rasilimali ya hiari ya `static-embed` ya Beast Search inafanya kazi kabisa kwenye kifaa katika `~3.7 MiB` ya RAM bila gharama kwa tokeni na urejeshaji wa papo hapo nje ya mtandao.

### Beast Search inalinganishwaje na Ollama au llama.cpp?

Ollama na llama.cpp huendesha modeli kamili za lugha za uzalishaji kwa mazungumzo na ukamilishaji, zikihitaji gigabaiti za RAM au VRAM. Beast Search haijaribu kuchukua nafasi ya LLM yako ya uzalishaji; ni safu nyepesi ya utafutaji, utoaji, na zana (`~31 MiB` binari, `~12 MiB` MCP RSS) ambayo inalisha muktadha safi wenye manukuu *ndani ya* Ollama, llama.cpp, au modeli yoyote ya wingu.

### Beast Search inalinganishwaje na mifumo ya MCP ya zana nyingi inayotoa zana 50+ tofauti?

Kutoa zana 50+ tofauti za MCP huingiza maelfu ya tokeni za schema kwenye kila zamu ya mazungumzo, ikiongeza ucheleweshaji na kuchanganya uteuzi wa zana. Beast Search inatoa zana **`1`** kamili ya MCP (`bs_run`) inayoongoza vitendo `53` rasmi vya kusoma tu, ikiweka gharama ya awali ya prompt kuwa ndogo huku ikihifadhi uoanifu kamili wa schema ya OpenAI `strict: true`.

### Beast Search inalinganishwaje na Readability.js au Trafilatura?

Readability.js inahitaji Node.js na Trafilatura inahitaji Python, kila moja ikijikita hasa kwenye usafishaji wa HTML ya makala. Beast Search inakusanya `dom_smoothie`, usafishaji wa msongamano wa maandishi wa CETD, uhifadhi wa majedwali/tanbihi, uchanganuzi wa `JSON-LD`, na `pdf_oxide` kuwa binari moja ya asili ya Rust isiyo na vitegemezi.

### Beast Search inalinganishwaje na `pdfplumber` au `pypdf`?

Zana za PDF za Python ni nzuri ndani ya daftari za sayansi ya data lakini zinahitaji runtime ya Python na magurudumu ya ziada ya asili. Beast Search inapachika `pdf_oxide` ya Rust salama (`icc-qcms` chaguo-msingi, zero C FFI `icc-lcms2`) moja kwa moja ndani ya `bs extract`, ikirudisha Markdown na uchunguzi wa zilizoskaniwa dhidi ya maandishi katika bomba lilelile la zana.

### Beast Search inalinganishwaje na `feedparser` (Python)?

`feedparser` ni maktaba ya zamani ya Python ya uchanganuzi wa RSS/Atom. Beast Search hutumia `feed-rs` ya Rust salama pamoja na `quick-xml` iliyoimarishwa (`DocType` na viota virefu vimekataliwa) ili uingizaji wa mipasho ufanyike kwa usalama ndani ya binari moja tuli.

### Beast Search inalinganishwaje na `whois` / `dig` / `nmap`?

`nmap` ni kichanganuzi hai cha milango ya mtandao kilichokusudiwa kwa majaribio ya miundombinu yaliyoidhinishwa. Beast Search ni tuli kabisa na ya kusoma tu (`bs osint` DNS/RDAP/CT/ukaguzi tuli, zero uchanganuzi hai au unyonyaji), na kuifanya iwe salama kwa utafiti wa kila siku na uthibitishaji wa kikoa.

### Beast Search inalinganishwaje na Yuka kwa alama za lebo ya chakula?

Yuka ni programu ya simu ya walaji inayojikita kwenye uchanganuzi wa misimbopau. `bs safety --category food-score` ya Beast Search inatoa alama ya uwazi, inayoweza kuandikwa katika hati, bila funguo ya `0–100` na `FoodScoreBreakdown` kamili kutoka Open Food Facts moja kwa moja ndani ya terminal yako au mtiririko wa kazi wa ajenti.

### Beast Search inalinganishwaje na kutumia kivinjari kisicho na kichwa kama Chrome au `obscura` moja kwa moja?

Vivinjari visivyo na kichwa ni bora kwa kutekeleza SPA za kisasa za kiholela, kuthibitisha mipangilio inayobadilika ya simu/desktop, na kunasa picha za skrini. Beast Search ni bora kwa upakuaji wa haraka wa HTTP/API, data iliyopangwa ya wima, utafutaji wa ndani, na DAG za utafiti za hatua 32. Mbinu bora ni kutumia `bs` kwa 90% ya usomaji/utafiti na kupanda kwenye kivinjari kisicho na kichwa tu wakati uonyeshaji wa kuona au hali ya DOM shirikishi inahitajika.

### Beast Search inalinganishwaje na kujenga kifuniko maalum cha MCP cha Python?

Hati maalum za Python zinahitaji usimamizi wa virtualenv, huvunjika kwenye magurudumu yanayokosekana, hazina `#![forbid(unsafe_code)]`, na mara chache hazitekelezi ufungaji wa DNS wa SSRF, uzuiaji wa uchafuzi wa `allow_local_roots`, au kisanduku cha mchanga cha QuickJS-NG. Beast Search inasafirisha mipaka hiyo ya usalama, vitendo 53 vyenye aina, na SDK 4 tayari kutumika.

### Beast Search inalinganishwaje na `lynx` au `w3m`?

`lynx` na `w3m` ni vivinjari shirikishi vya terminal vya kusoma kurasa kwa mkono. Beast Search imeundwa kwa mabomba ya ajenti yaliyopangwa na yanayosomeka na mashine, ikitoa schema za JSON, upakiaji wa `budget_tokens`, utekelezaji wa DAG ya `batch`, na Markdown iliyo tayari kwa manukuu.

### Beast Search inalinganishwaje na kuakisi kwa `wget`?

`wget` inaakisi miti ya HTML ghafi bila usafishaji wa kisemantiki, ugunduzi wa nakala, bajeti za tokeni, au mipaka ya prompt-injection. `bs crawl` ya Beast Search inaheshimu `robots.txt`, inaondoa nakala za kurasa zinazofanana, inasafisha boilerplate, na inatoa Markdown safi, fupi iliyo tayari kwa matumizi ya LLM.

### Beast Search inalinganishwaje na `git log` / `git grep`?

`git log` na `git grep` ni amri za asili zisizoweza kubadilishwa kwa shughuli kamili za Git. `bs git` ya Beast Search inaongeza muhtasari uliopangwa wa wachangiaji/mabadiliko (`--since`/`--author`/`--path`), tofauti za mifupa ya kiwango cha vyombo, wasaidizi wa wiki/michoro, na ufichuzi wa MCP uliofungwa na orodha ya kuruhusu ndani ya `bs_run`.

### Beast Search inalinganishwaje na wakusanyaji wa RSS/habari wa kulipia kama Feedly Pro?

Feedly Pro inatoa programu safi za kusoma za wingu na mipasho ya timu nyuma ya usajili wa kila mwezi. Beast Search inaendesha ufuatiliaji wa RSS/Atom bila funguo, sheria za tofauti za `bs watch`, na uratibu wa `bs news` ndani ya kompyuta kupitia `feed-rs` na vifurushi vya OPML bila kuhitaji akaunti.

### Ni lini *sipaswi* kutumia Beast Search peke yake?

Usitumie Beast Search peke yake wakati kazi inahitaji uandishi ulioidhinishwa (kufungua PR, kutuma barua pepe, kuhariri nyaraka za wingu), kuingia kwa kivinjari shirikishi/CAPTCHA, uthibitishaji wa mpangilio wa kuona wa CSS, OCR kwenye PDF za picha zilizoskaniwa, au majaribio hai ya kupenya. Unganisha `bs` na zana maalum za kuandika, otomatiki ya kivinjari, au vichanganuzi maalum vya DevSecOps kwa kazi hizo.

<!-- sanitize:comparison-end -->

## 8. SDK 4, CI na Majaribio

### Ni SDK zipi 4 rasmi zinazosafirishwa na Beast Search `v0.5.0`?

Beast Search inasafirisha SDK nne zinazofunika mkataba wa CLI ya `bs` kwa uthabiti: **Rust** (`crates/bs-sdk`), **Go** (`sdk/go`), **Python** (`sdk/python`), na **TypeScript/Node** (`sdk/ts`). Zote nne hutoa utatuzi wa kiotomatiki wa binari, wajenzi wa amri wenye aina, usimbuaji wa makosa uliopangwa, na majaribio rafiki ya nje ya mtandao.

### Kipaumbele cha utatuzi wa binari kinafanyaje kazi katika SDK zote?

Msaidizi wa `resolve_binary` wa `bs-sdk` ya Rust hukagua: (1) njia ya wazi iliyopitishwa kwa mteja, (2) kigezo cha mazingira cha `BS_BIN`, (3) saraka kwenye `PATH`, na (4) saraka chaguo-msingi za kache za OS. Ikiwa hakuna faili inayotekelezeka inayopatikana, inarudisha `BeastSdkError::BinaryNotFound` ikiorodhesha kila eneo lililotafutwa.

### SDK zinashughulikiaje makosa yaliyopangwa kutoka `bs`?

SDK zote huchanganua schema iliyogandishwa ya `ErrorEnvelope` (`1.0.0`) kutoka matokeo halisi ya JSON au mstari wa mwisho wa `{...}` uliotolewa na mchakato mdogo. Wapigaji hupokea sehemu zilizopangwa za `{ error, why, suggestion, example }` badala ya uchambuzi dhaifu wa regex juu ya maandishi ya stderr.

### `bs-sdk` inatoa ndoano zipi za mzunguko wa maisha katika Rust?

`bs-sdk` inafafanua sifa ya `SdkHook` inayotoa `HookEvent` (`SCHEMA_VERSION = "1.0.0"`) katika hatua tatu: `before_call` (ambayo inaweza kusitisha utekelezaji kwa `BeastSdkError::HookAborted`), `after_call` (na `elapsed_ms` na `exit_code`), na `on_error` (na `ErrorEnvelope` iliyosimbwa).

### Ninawezaje kujaribu webhooks za `bs-sdk` bila kufanya maombi halisi ya mtandao?

Ambatanisha `DryRunTransport` kwenye `WebhookHook` katika majaribio yako ya vitengo. Bado inaendesha `bs_core::ssrf::validate_url` dhidi ya kila URL lengwa na inarekodi mizigo ya `RecordedWebhookPost` kwenye kumbukumbu ili CI ibaki nje ya mtandao kabisa na ya kutabirika.

### Je, `crates/bs-sdk` ni salama kupachika katika huduma za Rust za `#![forbid(unsafe_code)]`?

Ndiyo. `bs-sdk` hulazimisha `#![forbid(unsafe_code)]` kwenye mzizi wa crate, hujengwa kwa usafi chini ya Edition 2024 na MSRV `1.101`, na haiongezi vitegemezi vizito vya ukwaruzaji au HTTP moja kwa moja kwenye crate ya programu yako.

### Ni mnyororo upi wa zana za Rust na MSRV vinavyohitajika kujenga Beast Search `v0.5.0`?

Workspace inahitaji **MSRV `1.101`** (`rustc 1.101.0`, Edition `2024`). Kusasisha na `rustup update stable` kunafungua `trim-paths = "object"`, `#[optimize(size/speed)]`, `Debug::*_with` iliyofichwa, `Vec::try_remove`, `split_once` ya kipande cha baiti, na `CommandExt::inherit_handles` ya Windows.

### Ni majaribio mangapi ya kiotomatiki yanayothibitisha Beast Search `v0.5.0`?

Mkusanyiko wa uthibitishaji wa `v0.5.0` unapita **majaribio `5,099` ya Rust** (`+ 53` doc-tests) pamoja na **majaribio `71` ya SDK za Go/Python/TypeScript**, jumla ya ukaguzi **`5,170`** wa kiotomatiki bila kushindwa (`0`) na bila majaribio yaliyopuuzwa (`0`).

### Majaribio `71` ya SDK zisizo za Rust yamegawanywa vipi?

Mikusanyiko ya SDK za Go, Python, na TypeScript kwa pamoja huendesha majaribio `71` ya mkataba, wajenzi, bahasha ya makosa, na utatuzi wa binari (katika `sdk/go`, `sdk/python`, na `sdk/ts`). Kila jaribio la SDK huendeshwa kwa utabirika nje ya mtandao bila funguo za API za moja kwa moja.

### Kwa nini kesi za `proptest` zinahesabiwa kama jaribio moja la kazi badala ya 256?

Kila kitalu cha `proptest!` huendesha ingizo `256` za nasibu katika PR CI (na `1,000` usiku), lakini ukaguzi wa Beast Search dhidi ya upanuzi wa nambari huhesabu kila kazi ya `proptest!` kama jaribio **1** halisi. Hiyo inahakikisha hesabu ya majaribio `5,099` ya Rust inaonyesha ufunikaji halisi na wa kipekee badala ya viongeza vya marudio.

### Picha za dhahabu za `insta` zina jukumu gani katika `bs-extract`?

Picha za `insta` zinafunga matokeo halisi ya Markdown katika vichanganuzi vyote 5 vya mipaka, vionyeshi vya majedwali, vitoaji vya tanbihi, na `extract --mode structured`. Mabadiliko yoyote yasiyotarajiwa katika uepukaji, ufungaji wa mipaka, au sehemu zilizopangwa yanashindwa kwa utabirika katika CI.

### Beast Search inajaribu vipi njia za makosa za HTTP na sindano ya hitilafu nje ya mtandao?

Majaribio ya ujumuishaji hutumia `wiremock` (`0.6`) kuzindua seva za majaribio za loopback zinazorudisha muda kuisha, vikomo vya kasi vya 429, HTML iliyoharibika, mabomu ya gzip, vitanzi vya uelekezaji upya, na XML isiyo halali. Hiyo inajaribu ustahimilivu kwa utabirika bila kugonga tovuti za wahusika wengine katika CI.

### `assert_cmd` + `predicates` inathibitisha nini kwa CLI ya `bs`?

Majaribio ya mkataba wa CLI hutekeleza binari iliyokusanywa ya `bs` kutoka mwanzo hadi mwisho na kuthibitisha misimbo ya kutoka, utenganishaji wa stdout/stderr, uhalali wa schema ya `--json`, ukimya wa `--offline`, na sehemu zilizopangwa za `ErrorEnvelope` katika majukwaa yote.

### Kuna malengo mangapi ya `cargo-fuzz` ndani ya hazina?

Workspace ya `fuzz/` ina **malengo `7` ya fuzz** yanayojaribu vichanganuzi visivyoaminika, usawazishaji wa URL, mabomba ya utoaji, washughulikiaji wa kumbukumbu/markup, na mipaka ya ingizo iliyopangwa. Crate zilizobadilishwa huendesha tena malengo yao ya fuzz wakati wa milango ya usalama.

### Kwa nini Beast Search huendesha `cargo-nextest` katika CI na uthibitishaji wa ndani?

`cargo-nextest` hutekeleza kila jaribio la Rust katika mchakato uliotengwa na ratiba sambamba, ikinasa muunganisho wa bahati mbaya wa hali ya kimataifa, kuharakisha mkusanyiko wa majaribio `5,099`, na kutoa muhtasari wazi wa kushindwa.

### Ninawezaje kuendesha mkusanyiko kamili wa majaribio ya Rust ndani ya kompyuta?

Endesha `cargo nextest run --workspace --all-targets` (au `cargo test --workspace --no-fail-fast`) ikifuatiwa na `cargo test --workspace --doc` kwa `doc-tests` `53`. Zote mbili zinahitaji Rust `1.101.0`+ na zinafanya kazi nje ya mtandao kabisa.

### Ninawezaje kuendesha mikusanyiko ya majaribio ya SDK za Go, Python, na TypeScript?

Endesha `go test ./...` ndani ya `sdk/go`, `pytest` ndani ya `sdk/python`, na `npm test` ndani ya `sdk/ts`. Kila mkusanyiko unathibitisha utengenezaji wa hoja zenye aina, uchanganuzi wa `ErrorEnvelope`, na utatuzi wa binari dhidi ya faili za majaribio.

### Ni vichambuzi vipi tuli vinavyoendeshwa kwenye kila lango la CI la Beast Search?

CI hulazimisha `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo audit` (udhaifu `0`), na `cargo deny check` (exit `0` kwa sera ya leseni ya `AGPL-3.0-only` na sheria za grafu ya vitegemezi).

### automated sanitization checks inalindaje commits za umma na nyaraka?

`the sanitization check` hukagua msimbo, nyaraka, SVG, majina ya faili na manifest kwa tokeni za siri, wamiliki wa vifurushi ambao hawajathibitishwa, faili zisizotakiwa na marejeleo ya nje yaliyo nje ya sehemu za ulinganisho.

### `the sanitization allowlist` inadhibiti nini?

Inaweka misamaha ya ukaguzi kuwa wazi, midogo na rahisi kukagua: ikiwa na tokeni za uagizaji wa crate zilizoidhinishwa, wamiliki wa manifest waliothibitishwa, majina ya wenyeji wa API za umma, faili za majaribio ya usalama na mipaka ya sehemu za ulinganisho. Haiwezi kamwe kuruhusu wamiliki ambao hawajathibitishwa au siri ghafi.

### `the strict pack license check` inathibitishaje vifurushi vya data?

Inahakikisha kuwa `sources/pack_manifest.toml` ina hash halisi za SHA-256 (hakuna za sifuri), wamiliki waliothibitishwa, `pin_verified = true` kwenye kila ingizo, leseni za Tier-A SPDX ndani ya `{CC0-1.0, Unlicense, US-Gov-PD}` pekee, na jumla ya ukubwa uliobanwa `<= 15,728,640` baiti (`15 MiB`).

### `the 500-entry FAQ validator` inakagua nini?

Inathibitisha UTF-8 halali bila herufi za uingizwaji au baiti za NUL, vichwa 10 kamili vya `##` na viwango (`35+55+60+130+55+30+45+35+35+20 = 500`), maswali ya kipekee, majibu ya kutosha (`>= 2` sentensi au `>= 120` herufi nje ya vitalu vya msimbo), alama za ulinganisho kwenye `## 7`, viungo halali vya jamaa, na hakuna vipimo vya zamani.

### `the internal link validator` inathibitisha nini?

Inachanganua viungo vya Markdown katika nyaraka za mzizi, `docs/`, `i18n/`, na `FAQ.md` ili kuthibitisha kuwa kila njia ya faili ya jamaa inaelekea kwenye faili iliyopo kwenye diski. Hiyo huweka uelekezaji wa nyaraka ukiwa na afya baada ya mabadiliko au uunganishaji wa crate.

### `the pre-release manifest check` inalindaje matoleo?

Inakagua kuwa mifuatano ya matoleo, MSRV `1.101`, metadata ya MCP (`server.json`), manifest za npm/PyPI, na violezo vya ufungashaji vya kabla ya toleo vinasawazishwa bila kutunga hash za SHA-256 za kumbukumbu za GitHub ambazo hazijatolewa.

### Kwa nini uendeshaji wa `CI=1` unahakikishiwa kutopakua uzani wa `static-embed`?

Wakimbiaji wa CI wa kiotomatiki huweka `CI=1` (au `CI=true`), ambayo Beast Search inachukulia kama ishara ya kiotomatiki ya kuruka upakuaji wa mbali wa `static-embed` na kunyamazisha arifa za stderr. Majaribio yanabaki ya haraka, ya kutabirika, na huru kutokana na upatikanaji wa nje wa Hugging Face.

### Je, ninaweza kuendesha majaribio ya `bs-core` chini ya `miri`?

Ukaguzi uliolengwa wa `miri` unaweza kuendeshwa kwenye crate safi za Rust na moduli ambazo haziunganishi `wreq`/BoringSSL au maktaba za TLS za C za jukwaa. Kwa sababu crate zote 14 za workspace hulazimisha `#![forbid(unsafe_code)]`, `miri` hutumika kama ukaguzi wa ziada kwenye miundo yoyote ya data ya Rust safi.

### Je, `cargo deny` inakagua leseni na crate za nakala/zilizopigwa marufuku?

Ndiyo. `cargo deny check` inathibitisha uoanifu wa leseni ya `AGPL-3.0-only` katika grafu nzima ya vitegemezi, inaashiria ushauri unaojulikana, inakagua upanuzi wa matoleo ya nakala, na inalazimisha orodha ya kuruhusu ya `deny.toml` (ikithibitisha `openssl-sys` haipo na hakuna mizizi mipya ya `zstd-sys` inayoonekana).

### Ni Vitendo vipi vya GitHub vinavyoharakisha ujenzi wa Rust katika CI?

Mtiririko wa CI hutumia vichujio vya njia (`dorny/paths-filter`) kwa njia za haraka za nyaraka pekee, kache iliyoshirikiwa ya Cargo (`Swatinem/rust-cache`), na kache ya hiari ya `sccache` kwa kila OS, pamoja na `[profile.ci-release]` (`lto = "thin"`, `codegen-units = 16`) kwa ujenzi wa haraka wa PR.

### Vifurushi vya SDK za Python na TypeScript vimesanidiwaje kwa uchapishaji?

`sdk/python/pyproject.toml` na `sdk/ts/package.json` hutangaza metadata ya `v0.5.0` iliyosawazishwa na Rust CLI na `server.json`. Zote mbili huakisi majina halisi ya bendera za CLI na schema ya `ErrorEnvelope` bila kuunganisha binari za nakala za jukwaa.

### SDK zinaonyeshaje wasaidizi wa `bs_run` au MCP dhidi ya mwito wa moja kwa moja wa CLI?

SDK 4 huita faili inayotekelezeka ya ndani ya `bs` moja kwa moja kwa kutumia wajenzi wa hoja wenye aina kwa ucheleweshaji mdogo zaidi na usawa kamili wa bendera za CLI. Kwa wenyeji wa ajenti wa AI wanaozungumza MCP, tumia `bs mcp` (stdio au HTTP) moja kwa moja ili kuonyesha `bs_run` (vitendo `53` rasmi).

### Nini hutokea ikiwa SDK inapitisha bendera batili au swali tupu?

Mchakato mdogo unatoka bila sifuri na mzigo wa JSON wa `ErrorEnvelope` uliopangwa ukieleza msimbo wa makosa, kwa nini ilitokea, pendekezo halisi, na mfano wa amri halali. SDK inaonyesha bahasha hiyo moja kwa moja ili wapigaji waweze kupona kwa usafi.

### Ukaguzi kamili wa mradi unaendeshwaje kwenye Windows?

CI na ukaguzi wa ndani kwenye Windows huendesha uumbizaji (`cargo fmt --check`), Clippy (`-D warnings`), `cargo-nextest` kwenye workspace yote na vikaguzi vya nyaraka na manifest kwa mfululizo, vikirekodi idadi halisi ya majaribio moja kwa moja kutoka kwa runner.

### Je, SDK zinalazimisha muda wa kusubiri (timeouts) au ughairi?

Wapigaji wanaweza kupitisha ughairi wa mchakato/muktadha (Go `context.Context`, timeouts za Python subprocess, Node `AbortSignal`, au utekelezaji maalum wa `CommandRunner` katika Rust) ili michakato midogo iliyokwama isiwahi kukwamisha huduma za juu.

### Ninawezaje kuthibitisha binari ya toleo ya ndani inalingana na `v0.5.0` na haina njia za mwenyeji zilizovuja?

Endesha `./target/release/bs.exe --version` kuthibitisha `bs 0.5.0`, kagua `./target/release/bs.exe status --json`, na uthibitishe kuwa hakuna mifuatano ya njia ya saraka ya nyumbani ya ndani inayoonekana katika binari iliyokusanywa (inayosimamiwa na `trim-paths = "object"`).

### Nambari halisi za vipimo vya utendaji na hesabu za majaribio zinarekodiwa wapi?

Picha zilizopangwa za vipimo zinaishi katika [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) na muhtasari unaosomeka na binadamu unaishi katika [`BENCHMARKS.md`](../../BENCHMARKS.md). Milango ya uthibitishaji ya CI hutengeneza upya hesabu za majaribio moja kwa moja kutoka kwa matokeo halisi ya mkimbiaji wa majaribio badala ya makadirio ya mikono.

## 9. Utatuzi wa Matatizo na Misimbo ya Makosa

### Kwa nini ninapata `LOCAL_ROOT_DENIED` ninapoita `bs_run` kwenye folda ya ndani?

Kwa chaguo-msingi, `allow_local_roots` ni tupu (`[]`) katika seva ya MCP, kwa hivyo kila kitendo cha njia ya ndani (`local`, `git`, `skill_search`, `pkg.manifest`, `colors.from_image`, `design.lint`) kinafungwa salama. Ongeza saraka halisi unayokusudia kuonyesha kwenye `allow_local_roots` katika `config.toml` yako na uwashe upya seva ya MCP.

### Kwa nini ninapata `SENSITIVE_PATH_DENIED` hata ndani ya saraka iliyoruhusiwa?

Beast Search inazuia bila masharti `.git`, `.ssh`, `.env*`, faili za vitambulisho, kutoroka kwa symlink kunakoelekeza nje ya mzizi ulioruhusiwa, na mitiririko mbadala ya data ya NTFS (ADS). Hamisha faili zisizo nyeti nje ya saraka za nukta zilizolindwa ikiwa unahitaji `bs local` izikague.

### Nini husababisha `KEYRING_UNAVAILABLE` wakati wa `bs auth set`?

Hakuna backend hai ya OS keyring iliyotambuliwa (kawaida katika kontena za Linux zisizo na kichwa, vipindi vya SSH bila D-Bus/Secret Service, au minyororo ya funguo iliyofungwa). Ama fungua/sanidi OS keyring yako au chagua wazi hifadhi ya faili ya ndani yenye ruhusa zilizozuiliwa kwa kupitisha `--accept-tos --allow-plaintext-auth-file`.

### Kwa nini `bs auth set` inashindwa na `TOS_NOT_ACCEPTED`?

Uliacha `--accept-tos`. Kwa sababu uthibitishaji wa hiari wa mitandao ya kijamii isiyo ya YouTube si rasmi na una hatari za ToS za jukwaa, `bs auth set` inahitaji kukiri wazi kupitia `--accept-tos` kila wakati kitambulisho kinapohifadhiwa.

### Ninawezaje kurekebisha `UNSUPPORTED_PLATFORM` kutoka `bs auth`?

`bs auth` inakubali vitambulisho vitano pekee: `x`, `instagram`, `linkedin`, `facebook`, na `tiktok`. YouTube inafanya kazi bila funguo kabisa na haihitaji `bs auth`.

### Kwa nini `bs auth set` ilirudisha `EMPTY_CREDENTIAL` au `CREDENTIAL_TOO_LARGE`?

`EMPTY_CREDENTIAL` inamaanisha mkondo wa stdin au kigezo cha mazingira kilikuwa tupu au chenye nafasi pekee; `CREDENTIAL_TOO_LARGE` inamaanisha mzigo ulizidi kikomo cha `64 KiB`. Thibitisha kuwa pipe yako au kigezo cha mazingira kinashikilia thamani ya kidakuzi/tokeni inayohitajika pekee.

### Nini husababisha `INVALID_ARGS` kwenye `bs auth set`?

Lazima utoe **ama** `--stdin` **au** `--from-env <ENV_VAR>`, kamwe si zote mbili na kamwe si kuacha zote mbili. Kagua pia kuwa kigezo cha mazingira kilichotajwa kimehamishwa kweli katika kipindi cha sasa cha shell kabla ya kuendesha `bs auth set`.

### `AUTH_NOT_CONFIGURED` na `AUTH_VERIFICATION_FAILED` zinamaanisha nini?

`AUTH_NOT_CONFIGURED` (`exit_code: 1`) inamaanisha hakuna kitambulisho kilichohifadhiwa kwa jukwaa hilo bado. `AUTH_VERIFICATION_FAILED` (`exit_code: 1`) inamaanisha rekodi ya metadata, `account_hash`, au ukaguzi wa kitambulisho cha AEAD ulishindwa; endesha `bs auth remove <platform>` na uongeze tena kitambulisho kwa usafi.

### Kwa nini URL inashindwa na kosa la SSRF au IP isiyo ya umma?

URL lengwa ilitatuliwa kuwa loopback, mtandao wa faragha wa RFC1918, link-local, CGNAT, cloud metadata, unique-local IPv6, IPv4-mapped IPv6, NAT64, au anwani ya 6to4, au ilielekezwa upya kwenye moja. Beast Search inazuia aina zote za IP zisizo za umma kwa muundo ili kuzuia SSRF.

### Kwa nini upakuaji ulisimama na kosa la kikomo cha uelekezaji upya?

Minyororo ya uelekezaji upya ina kikomo cha `MAX_REDIRECTS = 5`, na kila hatua inathibitishwa upya dhidi ya mlinzi wa SSRF. Ikiwa kiungo kinazunguka kupitia vitanzi vya ufuatiliaji/kuingia, pitisha URL rasmi ya lengwa moja kwa moja badala yake.

### Kwa nini upakuaji wa mbali ulishindwa na kosa la ufunguaji au kikomo cha ukubwa?

Ufunguaji wa HTTP gzip una kikomo cha `64 MiB`, utoaji wa zip wa `bs skill-search` ni `16 MiB`, inflate ya `bs colors --from-image` ni `32 MiB`, kumbukumbu za `bs update` ni `128 MiB`, na faili za hakikisho za `.sha256` ni `16 KiB`. Mizigo mikubwa sana au iliyoharibika inasitishwa mapema kulinda kumbukumbu ya mwenyeji.

### Kwa nini `bs extract` inakataa usemi wa kichujio wa `jaq`?

Kisanduku cha mchanga cha `jaq-core` kilichopachikwa kinalazimisha orodha ya kuruhusu ya AST inayopiga marufuku `while`, `until`, `repeat`, kujirudia kusiko na kikomo, na kazi zote za I/O. Andika upya usemi kwa kutumia chaguzi safi za sehemu, mabomba, safu, na vichujio vyenye mipaka.

### Kwa nini mpasho wa RSS au XML ulishindwa kuchanganuliwa?

`quick-xml` ya mtiririko inakataa matamko ya `Event::DocType`, upanuzi wa vyombo vya XML, na viota vya vipengele vyenye kina zaidi ya `16`. Ikiwa mpasho unatoa ukurasa wa makosa wa HTML au kifuniko cha DTD kilichoharibika, kagua URL moja kwa moja kwa `bs fetch`.

### `bs status --json` inayoonyesha `compact_extract_ready: false` inamaanisha nini?

Hiyo **inatarajiwa** katika `v0.5.0`, si kosa. Utoaji uliopangwa huendesha vichanganuzi vya kasi vya Rust salama bila kupakua modeli yoyote ya neva ya utoaji; kagua `static_embed_ready` na `last_error` kutathmini hali ya `static-embed`.

### Kwa nini `static_embed_ready: false` mara tu baada ya kusakinisha `bs`?

Ikiwa ulisakinisha nje ya mtandao, uliweka `BS_OFFLINE=1`, uliendesha chini ya `CI=1`, au ulipitisha `--no-fetch-runtime`, `bs` iliruka kwa makusudi kupakua `static-embed`. Hata ikiwa `static_embed_ready: false`, utafutaji na ufahirisi wa ndani vinaendelea kufanya kazi kupitia jedwali la akiba lililojengwa ndani.

### Ninawezaje kutatua `last_error` isiyo tupu katika `bs status --json`?

Kagua ujumbe katika `last_error`, kwa kawaida unaonyesha manifest ya `current.json` iliyoharibika, uthibitishaji wa saini wa `ed25519-dalek` ulioshindwa, au kutolingana kwa SHA-256 kutoka kwa upakuaji uliokatizwa. Ondoa saraka husika ya `<models_dir>/static-embed/` na uendeshe tena mtandaoni ili kuchukua nakala safi iliyothibitishwa.

### Kwa nini `bs mcp --http` ilirudisha `403 Forbidden` au `401 Unauthorized`?

`bs mcp --http` inahitaji uthibitishaji wa Bearer kwa chaguo-msingi (`401` ikiwa haipo/si halali) na inakataa vichwa vya kivinjari vya `Origin` visivyotarajiwa (`403`). Thibitisha kuwa mteja wako anatuma kichwa kilichosanidiwa cha `Authorization: Bearer <token>` na kinalingana na anwani ya loopback ya `Host` inayoruhusiwa.

### Kwa nini hatua ya `bs_run` `batch` inashindwa na kosa la uchafuzi (taint error)?

Uzuiaji wa uchafuzi kwa kila zana huzuia matokeo yasiyoaminika yaliyopakuliwa mapema katika DAG kuingia katika hoja za njia ya ndani (`local`, `git`, `manifest`, `from_image`, `verify_pin`, `lint`, `target`, `subpath`). Tenganisha ukaguzi wa faili za ndani katika hatua tofauti iliyoanzishwa wazi na mtumiaji badala ya kupitisha matokeo ya wavuti kwenye njia za ndani.

### Kwa nini jibu la `bs_run` limekatwa na njia ya faili ya umwagaji (spill-file path)?

Wakati jibu linazidi dari ya matokeo au `budget_tokens` iliyosanidiwa, `bs` huandika matokeo kamili kwenye faili ya umwagaji iliyotengwa na kurudisha muhtasari mfupi na njia ya faili. Pitisha `text_only: true`, punguza `limit`, au chagua sehemu pekee unazohitaji kwenye ombi linalofuata.

### Kwa nini amri ya `bs` inarudisha `INVALID_ARGS` na msimbo wa kutoka `2`?

Clap au kikaguzi cha amri kilikataa amri ndogo isiyojulikana, hoja ya lazima inayokosekana, au mchanganyiko batili wa bendera. Soma sehemu zilizopangwa za `hint`/`suggestion` na `example` katika JSON `ErrorEnvelope` kwa sintaksia kamili iliyorekebishwa.

### Kwa nini `bs local` ilirudisha matokeo sifuri kwenye msingi wa msimbo uliopo?

Kagua ikiwa kichujio chako cha swali (`--ext`, `--min-size`, `--max-size`, `--mime`) kiliondoa faili lengwa, au kama faili ziko ndani ya saraka za nukta zilizopuuzwa kama `.git`. Endesha tena na vichujio vipana zaidi au kagua njia maalum moja kwa moja.

### Kwa nini `bs safety` inarudisha ripoti tupu na onyo kwa msimbo wa nchi yangu?

Thamani isiyotambuliwa ya `--country` inarudisha `SafetyReport` tupu yenye `SAFETY_DISCLAIMER` na onyo linaloweza kuchukuliwa hatua likiorodhesha misimbo inayosaidiwa (`US`, `CA`, `GB`, `EU`, `IN`, `SG`, `JP`, `HK`, `AU`, `ZA`, `GLOBAL`). Majina mbadala kama `UK`, `England`, na `United States` husawazishwa kiotomatiki.

### Nifanye nini wakati mpasho mmoja wa kikanda unapoisha muda ndani ya `bs safety`?

`bs safety` hutumia ustahimilivu wa kushindwa kwa sehemu: mpasho wa kikanda uliopita muda au usio wa XML unarekodi ingizo katika `warnings[]` bila kuzuia mipasho yenye afya. Endesha tena na kichujio chembamba zaidi cha `--country` au kagua `warnings[]` kuona ni wakala gani wa juu uliorudisha kosa la HTTP.

### Kwa nini `bs search` inarudisha matokeo machache kuliko `--limit`?

Baadhi ya injini zisizo na funguo huweka kikomo cha kasi kwa milipuko au hurudisha matokeo machache ya kipekee baada ya uondoaji wa nakala wa RRF katika injini zote. Jaribu tena baada ya mapumziko mafupi, panua maneno yako, au ongeza amri maalum ya kikoa/wima (`bs docs`, `bs papers`, `bs git`).

### Kwa nini `bs fetch` inashindwa kwenye programu ya SPA yenye JavaScript nzito?

Ingawa `bs` hushughulikia changamoto nyepesi katika runtime yake iliyotengwa ya QuickJS-NG (`16 MiB` heap, `256 KiB` stack, `5 s` timeout), SPA kamili za upande wa mteja zinazohitaji utekelezaji wa DOM ya Chromium au vipindi vya kivinjari vilivyoidhinishwa ziko nje ya utoaji wa HTTP. Peleka URL hizo maalum kwenye zana ya kivinjari kisicho na kichwa.

### Kwa nini `bs` inaripoti PDF kuwa imeskaniwa na maandishi machache sana yaliyotolewa?

`pdf_oxide` hutoa mitiririko ya maandishi iliyopachikwa na hutambua PDF za picha pekee zilizoskaniwa kwa uaminifu bila kuendesha OCR. Katika `v0.5.0`, Beast Search haijumuishi modeli za OCR au Vision, kwa hivyo PDF za picha zilizoskaniwa zinahitaji kupitishwa kwenye OCR ya nje kwanza.

### Kwa nini `cargo build` inashindwa ikisema edition `2024` au `rust-version 1.101` haisaidiwi?

Mnyororo wako wa zana za Rust wa ndani ni wa zamani kuliko `1.101.0`. Endesha `rustup update stable` na uthibitishe `rustc --version` inachapisha `1.101.0` au mpya zaidi kabla ya kukusanya kutoka msimbo chanzo.

### Kwa nini `bs update` ilikataa kusakinisha kumbukumbu ya sasisho?

`bs update` inasitisha ikiwa faili ya `.sha256` inazidi `16 KiB`, kumbukumbu inazidi `128 MiB`, au SHA-256 iliyohesabiwa hailingani na hakikisho. Usipite kamwe ukaguzi wa hakikisho; jaribu tena dhidi ya kipengee rasmi cha toleo la GitHub.

### Kwa nini sioni ujumbe wa maendeleo wa stderr wakati wa utekelezaji wa `bs`?

Arifa za maendeleo zinafichwa kwa makusudi wakati `--quiet`, `--json`, `CI=1`, au pipe ya stderr isiyo ya TTY inatambuliwa ili JSON stdout na kumbukumbu za CI zibaki safi na zikisomeka na mashine.

### Kwa nini `bs` inakataa URL ya webhook iliyosanidiwa katika `config.toml`?

`WebhookHook` inathibitisha URL kupitia `bs_core::ssrf::validate_url`. Seva za majaribio za localhost (`127.0.0.1`), IP za faragha za LAN, na itifaki zisizo za HTTP(S) zimezuiwa; tumia kituo cha HTTPS cha umma katika uzalishaji au `DryRunTransport` katika majaribio ya vitengo.

### CLI ya `bs` inatumia misimbo gani ya kutoka (exit codes)?

`0` inaonyesha mafanikio, `1` inaonyesha hitilafu za runtime/uendeshaji (kama `AUTH_NOT_CONFIGURED`, `AUTH_VERIFICATION_FAILED`, au hitilafu za mtandao), na `2` inaonyesha hitilafu za matumizi, sera, au uthibitishaji uliofungwa (`INVALID_ARGS`, `KEYRING_UNAVAILABLE`, `TOS_NOT_ACCEPTED`, `CREDENTIAL_TOO_LARGE`).

### Kwa nini `bs` inashindwa kufungua hifadhidata yake ya ndani wakati mchakato mwingine wa `bs` unaandika?

Hifadhidata za `redb` zilizopachikwa hutumia kufuli za kipekee za kuandika katika michakato yote. Subiri amri ya wakati mmoja ikamilike, au tumia maswali ya kusoma tu (`bs status --json`) ambayo hayagombanii kufuli za kuandika.

### Kwa nini Windows inaripoti kosa la ruhusa wakati wa kuhifadhi faili za auth za maandishi wazi?

Wakati `--allow-plaintext-auth-file` inatumika kwenye Windows, `bs` inatumia SID ACL ya mtumiaji wa sasa kupitia `icacls`. Hakikisha saraka ya kache iliyotatuliwa chini ya `%LOCALAPPDATA%\beast-search` inamilikiwa na akaunti yako ya mtumiaji na haizuiwi na controlled-folder access.

### Ninawezaje kutatua `bs` inayoshindwa ndani ya mwenyeji wa MCP kama Cursor au mwenyeji mwingine wa IDE?

Kwanza thibitisha njia halisi ya binari na `--version` iliyochapishwa moja kwa moja kwenye terminal yako, kisha endesha `bs status --json` na ujaribu `bs mcp` kupitia stdio kwa mkono. Matatizo ya kawaida ya mwenyeji hutokana na maingizo ya zamani ya `PATH`, `allow_local_roots` inayokosekana, au binari ya zamani ya `bs` iliyofichwa mapema kwenye `PATH`.

### Ninawezaje kunasa uchunguzi safi kwa ripoti ya hitilafu?

Endesha `bs --version`, `bs status --json`, na urudie amri inayoshindwa na `--json` (ukificha njia zozote za faragha au URL) pamoja na jina na toleo la OS yako. Usiweke kamwe vidakuzi, tokeni, au siri za `bs auth` kwenye suala la umma la GitHub.

## 10. Leseni, Utawala na Jumuiya

### Beast Search (`bs`) inasambazwa chini ya leseni gani?

Beast Search inachapishwa chini ya **GNU Affero General Public License v3.0 only (`AGPL-3.0-only`)**, kama ilivyoelezwa katika [`LICENSE`](../../LICENSE) na `Cargo.toml`. Ikiwa utarekebisha Beast Search na kuitoa kama huduma ya mtandao, `AGPL-3.0-only` inahitaji kufanya msimbo wako chanzo unaolingana upatikane chini ya leseni ileile.

### Je, leseni pacha ya kibiashara inapatikana kwa mashirika yasiyoweza kutumia `AGPL-3.0-only`?

Ndiyo. Kama ilivyoandikwa katika [`CLA.md`](../../CLA.md), wadumishaji wanaweza kutoa Beast Search chini ya leseni mbadala pacha ya kibiashara kwa mashirika ambayo sera zao za kufuata sheria zinazuia kupitisha `AGPL-3.0-only`. Wasiliana kupitia hazina ya GitHub kuuliza.

### `CLA.md` ni toleo gani na inatoa nini?

[`CLA.md`](../../CLA.md) inadumisha maandishi yake yaliyoanzishwa ya leseni pacha ya kibiashara ya **`v0.2.0`** (ikirejelea `AGPL-3.0-only`). Kwa kuwasilisha mchango, unatoa leseni za hakimiliki na hataza za kudumu, za dunia nzima, na zisizo na mrabaha ili mradi uendelee kusambazwa chini ya `AGPL-3.0-only` na leseni pacha ya hiari ya kibiashara.

### Je, ninapaswa kusaini `CLA.md` kando kabla ya kufungua PR ndogo?

Hakuna fomu tofauti ya karatasi inayohitajika, kuwasilisha pull request, kiraka, au mabadiliko ya nyaraka kunaonyesha kukubaliana na masharti katika [`CLA.md`](../../CLA.md). Ikiwa unachangia kwa niaba ya mwajiri, thibitisha kwanza kuwa una idhini ya kukubaliana na masharti hayo.

### Ni leseni zipi za SPDX zinazoruhusiwa kwa vifurushi vya data vya Tier-A vilivyounganishwa?

Vifurushi vya Tier-A vilivyounganishwa ndani ya Beast Search lazima vitumie leseni za SPDX sawa na kikoa cha umma pekee kutoka `{CC0-1.0, Unlicense, US-Gov-PD}`. Orodha yoyote isiyo na wakfu wazi unaoendana (kama `NOASSERTION` au `All Rights Reserved`) inashushwa hadi Tier-B ya runtime pekee au kuondolewa.

### Ni vifurushi vingapi vya data vya Tier-A vilivyounganishwa katika `v0.5.0` na ukubwa wao wa jumla ni upi?

`v0.5.0` inaunganisha **vifurushi `10` vya data vya Tier-A vilivyothibitishwa** vilivyobanwa na `ruzstd` ya Rust salama, jumla ya **baiti `636,640`** dhidi ya kikomo kikali cha baiti `15,728,640` (`15 MiB`) (`4.05%` ya bajeti). Kila pini ina SHA halisi ya commit iliyothibitishwa na `pin_verified = true` katika `sources/pack_manifest.toml`.

### Leja ya clone yenye maingizo `96` inayorejelewa katika nyaraka za utawala ni nini?

Wakati wa uhandisi wa `v0.5.0`, hazina za rejea za nje **96** zilikaguliwa chini ya leja ya clean-room clone ya safu 14 ikirekodi SHA za commit za 40-hex zilizofungwa, leseni za SPDX, maelezo ya ukaguzi, na muhtasari wa clean-room. Hakuna msimbo wa leseni isiyoendana ulionakiliwa neno kwa neno, na clones za muda zilifutwa baada ya milango ya awamu kupita.

### Kwa nini `spdx-license-list` na orodha kama hizo huwekwa katika Tier-B badala ya Tier-A?

Wakati hazina haina faili ya mzizi ya `LICENSE` au wakfu wazi wa `CC0-1.0` (kwa mfano, `spdx/license-list-data` ilirudisha `NOASSERTION` na kijachini cha wavuti cha "All Rights Reserved"), Beast Search inakataa kuiunganisha kama Tier-A. Kuiweka nje ya Tier-A kunalinda wasambazaji wa chini dhidi ya leseni zenye utata.

### Beast Search inaongozwaje (governance)?

Beast Search ni mradi wa chanzo huria **unaoongozwa na mdumishaji** unaosimamiwa na [`GOVERNANCE.md`](../../GOVERNANCE.md) na [`MAINTAINERS.md`](../../MAINTAINERS.md). Mdumishaji Mkuu ana jukumu la mwisho la kuidhinisha matoleo, mkao wa usalama, viwango vya usanifu, na usimamizi wa jamii.

### Mabadiliko ya kusanifu au yanayovunja uoanifu yanaamuliwaje?

Marekebisho ya hitilafu ya kila siku, majaribio, na nyaraka huingia kupitia pull requests za kawaida mara ukaguzi na CI vinapopita. Mabadiliko yanayovunja bendera za CLI, schema za `bs_run` MCP, mipaka ya crate, seti za overlay/pack, au chaguo-msingi za usalama yanahitaji majadiliano katika Suala la GitHub au PR kwanza na lazima yaandikwe katika [`UPGRADING.md`](../../UPGRADING.md).

### Ni viwango vipi vikuu vya kiufundi ambavyo kila PR inayokubaliwa lazima ilinde?

PR zinazokubaliwa hulinda `#![forbid(unsafe_code)]` katika crate zote 14 za workspace na `bs-cli/src/main.rs` (`MSRV 1.101`, Edition `2024`, `trim-paths = "object"`), chaguo-msingi za usalama zilizofungwa (`allow_local_roots = []`, `bs auth` iliyofungwa), uso wa MCP wa zana 1 `bs_run` (vitendo `53`), na uthibitishaji wa vitendo (majaribio `5,099` Rust + `53` doc + `71` Go/Py/TS = `5,170`).

### Ninapaswa kuripoti wapi hitilafu, maombi ya vipengele, au makosa ya uchapaji katika nyaraka?

Fungua Suala la GitHub katika [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search) pamoja na `bs --version`, maelezo ya OS, hatua kamili za kurudia, na matokeo yanayotarajiwa dhidi ya halisi. Kumbuka usichapishe kamwe udhaifu wa usalama au vitambulisho vya faragha katika masuala ya umma.

### Ufichuzi wa usalama unashughulikiwaje?

Ripoti za usalama huenda pekee kupitia GitHub Security Advisories za faragha kama ilivyoelezwa katika [`SECURITY.md`](../../SECURITY.md). Unaweza kutarajia uthibitisho wa awali ndani ya **saa 72** ukifuatiwa na tathmini iliyoratibiwa na ufichuzi mara marekebisho yanapothibitishwa.

### Je, Beast Search ina Kanuni za Maadili?

Ndiyo. Nafasi zote za jamii, masuala, na pull requests hufuata [`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md) ili kuweka mijadala kuwa yenye kujenga, yenye kukaribisha, na yenye mwelekeo wa kiufundi.

### Je, Beast Search inaandika viwango vya ufikiaji?

Ndiyo. [`ACCESSIBILITY.md`](../../ACCESSIBILITY.md) hufuatilia usomaji wa CLI, chaguo za matokeo rafiki kwa visoma skrini, mbadala za maandishi wazi/JSON, sifa za `aria-label` za SVG, na urahisi wa TUI.

### Nyaraka za Beast Search zinashughulikia lugha ngapi?

Beast Search inadumisha nyaraka zilizotafsiriwa na FAQ za lugha mbalimbali katika **lugha 19** chini ya `i18n/` (`ar`, `bn`, `de`, `es`, `fr`, `hi`, `id`, `it`, `ja`, `ko`, `pl`, `pt-BR`, `ru`, `sw`, `ta`, `tr`, `ur`, `vi`, na `zh-CN`), zikithibitishwa kwa usafi wa UTF-8, uhalali wa viungo, na hesabu kamili za FAQ.

### Njia bora kwa mchangiaji mpya kuanza ni ipi?

Soma [`CONTRIBUTING.md`](../../CONTRIBUTING.md), [`GOVERNANCE.md`](../../GOVERNANCE.md), na [`AGENTS.md`](../../AGENTS.md), thibitisha mnyororo wako wa zana za ndani unaendesha Rust `1.101.0`, na endesha `cargo test --workspace --no-fail-fast` kuthibitisha msingi safi. Maboresho madogo kwa majaribio, nyaraka, urahisi wa SDK, au kesi za pembeni za kichanganuzi ni pull requests nzuri za kwanza.

### Je, wachangiaji wa wahusika wengine wanapewa sifa katika matoleo?

Ndiyo. Michango inayokubaliwa inatambuliwa katika historia ya Git na maelezo ya toleo ndani ya [`CHANGELOG.md`](../../CHANGELOG.md), na wachangiaji wanaosaidia kuboresha nyaraka, vipimo, au ripoti za usalama huimarisha mradi mzima.

### Je, Beast Search inahitaji akaunti zozote za kibiashara au huduma za kulipia ili kuchangia?

Hapana. Kwa sababu Beast Search haina funguo, ni Rust salama, na inaungwa mkono na majaribio `5,170` ya nje ya mtandao, unaweza kujenga, kujaribu, kukagua fuzz, na kuthibitisha pull requests ndani ya kompyuta bila kununua funguo zozote za API au mikopo ya wingu.

### Ninawezaje kupata taarifa kuhusu matoleo mapya ya `bs` na vipimo vya utendaji?

Fuatilia matoleo kwenye GitHub, kagua [`CHANGELOG.md`](../../CHANGELOG.md) kwa maelezo ya toleo, kagua [`BENCHMARKS.md`](../../BENCHMARKS.md) kwa picha za utendaji zinazorudiwa, na endesha `bs update` kila wakati unapotaka kuboresha binari yako ya ndani kwa usalama na uthibitishaji wa SHA-256.
