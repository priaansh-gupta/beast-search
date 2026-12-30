<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs): Ricerca web in Rust senza chiavi API, stealth fetch, ricerca approfondita, shopping e coupon, Identity Lookup e server MCP a 1 strumento" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Rilascio v0.5.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 crate pure safe-Rust" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="MCP 1 strumento bs_run (53 azioni)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 guide" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Licenza: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Smetti di pagare tariffe API a credito o di avviare gigabyte di Chrome headless solo per cercare sul web.**
**Un unico binario pure safe-Rust (`v0.5.0`, MSRV `1.101`) offre 40 flussi di ricerca, approfondimento, mercati e intelligence senza chiavi API come CLI, server MCP a 1 strumento (`bs_run`, `readOnlyHint: true`, `53` azioni canoniche) e SDK in 4 linguaggi.**

Nessun bisogno di Python, Node.js, Deno, Docker o Chromium. Zero chiavi API obbligatorie. Durante l'installazione, `bs` configura il suo **runtime locale compatto** (`static-embed` per indicizzazione semantica su dispositivo, `~29 MiB` in cache / `~3.7 MiB` compresso, verificato SHA-256) così l'indicizzazione gira **100% localmente sulla tua CPU** senza chiamate cloud e con fallback offline fluido. L'estrazione strutturata (`compact-extract`) usa parser deterministici pure-Rust rapidi (`JSON-LD`, blob di idratazione, tabelle HTML, densità DOM, estrattori PDF/markup) senza alcun download di modelli neurali di estrazione.

```bash
npx @priaansh-gupta/beast-search
```

*Si avvia subito e lancia la configurazione interattiva `bs install`. Vedi [tutte le opzioni di installazione](#installazione-rapida-e-collegamento-al-tuo-agente-ai) per Homebrew, Scoop, Cargo, Python (`uvx`) e Docker.*

**[Installazione rapida](#installazione-rapida-e-collegamento-al-tuo-agente-ai)** · **[Funzionalità](../../FEATURES.md)** · **[Documentazione (68 guide)](../../docs/README.md)** · **[Benchmark](../../BENCHMARKS.md)** · **[FAQ](../FAQ/it.md)** · **[SDK](#sdk-e-pacchetti)** · **[Sicurezza e licenza](#sicurezza-privacy-e-licenza)**

---

## Matrice delle funzionalità

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Matrice delle 40 funzionalità di Beast Search (20 a sinistra, 20 a destra)" width="100%" />
</p>

| Core Web, AI, Dev e Design | Ecosistemi, Scoperta e Vita Quotidiana |
| :--- | :--- |
| **Web Search**: Risultati puliti e ordinati da più motori di ricerca senza chiavi API | **Startups, Investors & Grants**: Monitora nuovi lanci, round attivi, atti degli investitori e bandi non diluitivi |
| **Stealth Fetch**: Leggi pagine web moderne protette senza sprecare memoria browser | **Lead Finder**: Individua segnali di acquisto pubblici B2B/B2C in modo etico |
| **Smart Extract**: Trasforma pagine dense, PDF, documenti e fogli in Markdown pulito | **Events, Vendors & Sponsors**: Trova venue, fornitori locali, community pubbliche e sponsor passati |
| **Document Index**: Alberi di sezioni senza embedding, punteggio boilerplate ed estrazione tabelle | **Shopping & Coupons**: Confronta prodotti nel mondo, verifica valute e trova offerte reali |
| **Site Crawl & Map**: Esplora la struttura completa di un sito, sitemap e pagine chiave in secondi | **Legal & Finance**: Cerca norme ufficiali, regolamenti, giurisprudenza e atti pubblici in 7 giurisdizioni |
| **Deep Research**: Sintesi strutturate con citazioni da fonti corroborate e recenti | **Consumer Safety**: Controlla richiami globali, foglietti illustrativi, prezzi e punteggi alimentari su 26 fonti |
| **Multi-Step Workflows**: Concatena DAG da 32 passi con 10 preset `recipes/*.json` pronti all'uso | **APIs, Free Tiers & Alternatives**: Esplora API pubbliche curate e crea uno stack iniziale a costo zero |
| **Price & Page Watch**: Monitora minimi storici, riassortimenti e diff JSONPath/CSS in locale | **Global Markets, Trade & Crypto**: Indicatori macro, commercio e mercati read-only (`markets` #53) con avvertenza obbligatoria |
| **On-Device Intelligence**: Indicizzazione semantica CPU `static-embed` (`~29 MiB` in cache) + estrazione deterministica | **Jobs & Hiring**: Parser ATS pure-Rust, specifiche multi-board, JSON-LD, filtri zero-LLM e `bs jobs --analyze` |
| **Skill Search**: Scopri skill per agenti AI e analizzane i rischi prima dell'installazione | **Web & Identity Check**: `bs hunter --site` passivo (header, TLS, DoH DNS, blocklist) + footprint |
| **Live Docs**: Recupera documentazione aggiornata di framework, librerie e linguaggi | **Universities & Scholarships**: Confronta atenei globali, borse di studio, test e scambi |
| **Open Datasets**: Reranker multi-sorgente, licenze e anteprime HF più controlli euristici di qualità | **Papers, Books & Patents**: arXiv, bioRxiv, medRxiv, Crossref, BibTeX/RIS e registri di provenienza |
| **Package Safety & Bugs**: `bs vuln`/`cve`/`sec` (NVD 2.0, KEV, EPSS, OSV, GHSA, MITRE) + export SARIF | **News & Trends**: Feed RSS/Atom in streaming via `quick-xml`/`feed-rs` (`bs-social::news`), calendari e trend |
| **Security Scanner**: Regole statiche passive per segreti, link OWASP, PR diff-gating e schemi di triage | **Media, Music & Sound**: Trova immagini, video, icone, brani, testi, radio ed effetti sonori gratuiti |
| **Git Intelligence**: `bs git --anatomy`, mappe PageRank, suggerimenti ADR e ricevute `estimated_tokens_saved` | **Reddit & Discord**: Scopri discussioni reali, problemi ricorrenti e server pubblici attivi |
| **SEO, GEO & AEO**: Individua gap di ranking, prontezza AI, keyword e correzioni di accessibilità | **X & Threads**: Segui conversazioni pubbliche, aggiornamenti e dibattiti sui microblog |
| **Design Systems**: Estrai colori, spaziature e token da siti reali in specifiche pronte all'uso | **YouTube, TikTok & IG**: ID Shorts/embed/live, `oEmbed`, sottotitoli e `--media-sidecar` opzionale |
| **UI & Themes**: Scegli librerie di componenti curate, preset di temi e pattern di conversione | **Travel, Visas & Maps**: Esplora guide visti ufficiali governative e luoghi locali |
| **Fonts & Colors**: Esplora font open, scale tipografiche fluide e palette accessibili | **File Search**: Analizza file locali in sicurezza con `grep-searcher`, duplicati, metadati, minacce e chat AI |
| **Intent & Pain Points**: Individua intenzioni di acquisto, lamentele e confronti con analisi del sentiment | **Analytics & Monitoring**: `bs status --json`, `bs analytics` (`redb`), `bs hook` e canary settimanali |

---

## Benchmark e dati verificati `v0.5.0`

I numeri finali LLVM PGO di `bs 0.5.0` sono tracciati in [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) e [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Metrica | Risultato verificato `v0.5.0` | Dettaglio |
| :--- | :--- | :--- |
| **Workspace e toolchain** | **`14` crate pure safe-Rust** | MSRV **`1.101`** (Rust `1.101.0`, Edition `2024`, `trim-paths = "object"`) |
| **Test automatizzati** | **`5,099` Rust (+ `53` doc) + `71` Go/Py/TS = `5,170`** | `0` falliti, `0` ignorati |
| **Sicurezza e licenze** | **`0` CVE · `cargo deny` exit `0`** | `#![forbid(unsafe_code)]`, `96` voci verificate nel clone-ledger |
| **Pacchetti dati (`ruzstd`)** | **`10` pacchetti Tier-A (`636,640 B`)** | Compressi entro il limite di `15 MiB` (`4.05%`) |
| **MCP `bs_run` (200 chiamate)** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1` strumento (`53` azioni), `11.71 MiB` RSS, `0` errori |
| **Avvio a freddo e binario (PGO `v0.5.0`)** | **`53.74 ms` mediana (`--version`)** | `55.86 ms` `status --json`, `44.74 MiB` (`46,909,440` B), `0.10%` drift 1k req |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Confronto Benchmark Beast Search v0.5.0" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### Quando combinarlo / Come si confronta

Posizionamento fattuale rispetto ai flussi open-source e cloud più diffusi:

| Approccio | Beast Search (`bs`) | Flusso alternativo |
| :--- | :--- | :--- |
| **URL-to-Markdown e Crawling** | Un unico binario Rust locale, zero costi per credito, senza Docker | API hosted (es. Firecrawl) scambiano l'esecuzione locale con code cloud gestite |
| **Ricerca per agenti con citazioni** | Ricerca multi-motore senza chiavi e brief di ricerca a 4 fasi con fonti | Strumenti API-first (es. Tavily, Exa, Perplexity) offrono indici gestiti e sintesi LLM |
| **Fetch di pagine protette** | Impersonazione TLS leggera e JS in sandbox | Browser headless (es. Crawl4AI, Playwright) avviano Chromium completo per app client pesanti |
| **Meta-Search self-hosted** | Motori integrati in un solo binario, più supporto opzionale per SearXNG | SearXNG self-hosted offre UI web multiutente e server Python via Docker |
| **Identity Lookup** | Handle, domini, tech stack, RDAP, CT e controlli IOC in un comando | Strumenti dedicati (es. Sherlock, Maigret, Findomain) si focalizzano su singole attività recon |
| **Audit SEO, GEO e AEO** | Scoperta keyword da segnali pubblici, audit di pagina e accessibilità | Suite commerciali (es. DataForSEO, Ahrefs) aggiungono clickstream e grafi backlink proprietari |
| **Sicurezza delle Skill** | Scansione statica e pinning anti-manomissione prima dell'installazione | Scanner enterprise (es. Snyk Agent Scan, SkillSpector) si integrano con dashboard policy |
<!-- sanitize:comparison-end -->

---

## Installazione rapida e collegamento al tuo agente AI

### 1. Installa la CLI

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

**Binario Rust precompilato (Cargo Binstall):**

```bash
cargo binstall bs-cli
```

**Launcher Python (senza Rust/Node):**

```bash
uvx --from beast-search-cli bs --version
```

**Docker (container read-only):**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Collega il tuo IDE di coding AI

Esegui `bs install` (o `bs install --dry-run`) per configurare i client installati senza toccare gli altri server MCP. Rimuovi quando vuoi con `bs uninstall`.

<!-- sanitize:comparison-start -->
| IDE / Agente | Configurazione |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` poi `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (TUI multi-selezione interattiva) |
<!-- sanitize:comparison-end -->

### 3. Avvia il server MCP a 1 strumento (`bs_run`)

```bash
bs mcp                                                                            # stdio: 1 strumento (bs_run, 53 azioni)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

Ogni errore restituisce un envelope strutturato auto-correttivo (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) così utenti e agenti AI recuperano al tentativo successivo.

---

## Architettura

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Architettura workspace pure safe-Rust a 14 crate di Beast Search" width="100%" />
</p>

---

## Catalogo funzionalità e documentazione

Ogni funzionalità dispone di una guida in **[`docs/README.md`](../../docs/README.md)** (`68` guide Markdown):

| Categoria | Guide | Flussi principali |
| :--- | :---: | :--- |
| **Core Web, Ricerca e Config** | `12` | Ricerca web, stealth fetch, estrazione Markdown, crawl e mappa sito, batch DAG, ricette (`recipes/*.json`), deep research, overlay personalizzati, SDK |
| **Developer, Sicurezza e Design** | `11` | Documentazione live, architettura git, audit pacchetti, sicurezza skill, Identity Lookup, audit SEO/GEO/AEO, design system, UI, font, colori, API e free tier |
| **Dati, Mercati, Commercio e Scoperta** | `31` | Shopping e coupon, Lead Finder (`prospects`), ricerca legale (`legal`), sicurezza consumatori (`safety`), mercati globali (`markets` #53), lavoro, startup, investitori, bandi, sponsor, università e borse, viaggi e visti, articoli, libri, brevetti, dataset, news, community, musica ed SFX, media, mappe e social |
| **File locali, MCP, Operazioni e Piattaforma** | `14` | File intel read-only, watch, sessioni AI, MCP `bs_run` a 1 strumento, skill unificata (`1` + `7` ref), installer, benchmark, auto-aggiornamento, shell, [`auth`](../../docs/auth.md), [`analytics`](../../docs/analytics.md), [`hooks`](../../docs/hooks.md), [`runtime`](../../docs/runtime.md), [`monitoring`](../../docs/monitoring.md) |

---

## SDK e pacchetti

| Ecosistema | Pacchetto | Ideale per |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.0"` ([guida](../../docs/sdk.md)) | Builder tipizzati nativi, hook, webhook sicuri SSRF o integrazione diretta dei crate |
| **Python** | [`beast-search`](../../sdk/python/) (`pip install beast-search`) | Pipeline AI tipizzate e flussi dati |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/) (`uvx --from beast-search-cli bs`) | Launcher binario verificato SHA-256 (senza Rust/Node) |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/) (`npm install @priaansh-gupta/beast-search-sdk`) | SDK ESM zero-dipendenze per Node.js, web app e toolchain per agenti |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.0) | Servizi backend leggeri che incapsulano la CLI locale `bs` |
| **npm CLI** | `@priaansh-gupta/beast-search` | Installazione istantanea con verifica automatica SHA-256 (senza toolchain Rust) |

---

## Sicurezza, privacy e licenza

- **Sicurezza di memoria e dipendenze:** `#![forbid(unsafe_code)]` su tutti i `14` crate del workspace e `bs-cli/src/main.rs` (`0` blocchi `unsafe {`); `cargo audit` **`0` vulnerabilità**, `cargo deny` exit `0` (vedi [`SECURITY.md`](../../SECURITY.md)).
- **Default fail-closed:** `allow_local_roots = []` su ogni azione MCP con path locale e blocco taint `batch` per strumento; portachiavi OS di `bs auth` fail-closed (`KEYRING_UNAVAILABLE` salvo `--accept-tos --allow-plaintext-auth-file` esplicito).
- **SSRF e DNS Pinning:** Rifiuta schemi non HTTP(S), credenziali, `localhost`, IPv4/IPv6 privati/loopback/link-local/CGNAT/ULA, NAT64 e 6to4; blocca gli IP validati e ricontrolla ogni redirect (`MAX_REDIRECTS = 5`).
- **Sandbox QuickJS-NG offline:** Heap `16 MiB`, stack `256 KiB`, interrupt `5s`; nessun accesso a filesystem, rete, processi o env.
- **Protezione anti-spoofing visti ufficiali:** `bs visas` limita i portali a domini governativi ufficiali verificati evitando tariffe obsolete hardcoded.
- **Licenza:** Rilasciato sotto **[`AGPL-3.0-only`](../../LICENSE)**. È disponibile una **doppia licenza commerciale** per le organizzazioni che non possono adottare `AGPL-3.0-only` (vedi [`CLA.md`](../../CLA.md)).

---

[Contribuire](../../CONTRIBUTING.md) · [Codice di condotta](../../CODE_OF_CONDUCT.md) · [Governance](../../GOVERNANCE.md) · [Maintainer](../../MAINTAINERS.md) · [Sicurezza](../../SECURITY.md) · [Accessibilità](../../ACCESSIBILITY.md) · [Aggiornamento](../../UPGRADING.md) · [FAQ](../FAQ/it.md) · [Changelog](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Indice LLM](../../llms.txt) · [Riferimento LLM completo](../../llms-full.txt)
