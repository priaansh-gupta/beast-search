<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — Ricerca web in Rust senza chiavi API, stealth fetch, ricerca approfondita, shopping e coupon, ricerca identità e server MCP" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 guide" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Licenza: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Smetti di pagare API a consumo o di avviare gigabyte di Chrome headless solo per cercare sul web.**
**Un singolo binario Rust da 26.92 MiB ti offre oltre 32 flussi di lavoro di ricerca, analisi, shopping e intelligence senza chiavi API — pronto come plugin per agenti AI, CLI autonoma e SDK multilingua.**

Non richiede Python, Node.js, Deno, Docker o Chromium.

```bash
npx @priaansh-gupta/beast-search   # Esegui subito e avvia la procedura guidata interattiva `bs install`
```

**[Installazione rapida](#installazione-rapida-e-connessione-allagente-ai)** · **[Funzionalità](../../FEATURES.md)** · **[Documentazione (62 guide)](../../docs/README.md)** · **[Benchmark](../../BENCHMARKS.md)** · **[FAQ](../../FAQ.md)** · **[SDK](#sdk-e-pacchetti)** · **[Sicurezza e licenza](#sicurezza-privacy-e-licenza)**

---

## Matrice delle funzionalità

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Matrice delle funzionalità a 32 schede di Beast Search (16 a sinistra, 16 a destra)" width="100%" />
</p>

| Web di base, AI, Sviluppo e Design | Ecosistemi, Scoperta e Vita quotidiana |
| :--- | :--- |
| **Ricerca web** — Risultati puliti e classificati da più motori di ricerca senza chiavi API | **Startup, investitori e sovvenzioni** — Segui nuovi lanci, round attivi, documenti degli investitori e bandi a fondo perduto |
| **Stealth Fetch** — Leggi pagine web moderne e protette senza appesantire la memoria del browser | **Eventi, fornitori e sponsor** — Trova location, fornitori locali, community pubbliche e sponsor di eventi |
| **Estrazione intelligente** — Trasforma pagine affollate, PDF, documenti e fogli in Markdown nitido e leggibile | **Shopping e coupon** — Confronta prodotti nel mondo, verifica i prezzi convertiti in valuta e trova offerte reali |
| **Crawl e mappa del sito** — Scopri l'intera struttura di un sito, le sitemap e le pagine principali in pochi secondi | **API e piani gratuiti** — Esplora API pubbliche curate e costruisci uno stack iniziale a costo zero per qualsiasi progetto |
| **Ricerca approfondita** — Ottieni report strutturati e con citazioni basati su fonti verificate e risultati aggiornati | **Personalizzabilità** — Aggiungi i tuoi feed, directory e preferenze senza compromettere i valori predefiniti |
| **Flussi batch** — Concatena decine di passaggi per eseguire ricerche complesse in un'unica volta | **Lavoro** — Cerca aziende verificate, feed dal vivo e bacheche regionali con abbinamento intelligente dei ruoli |
| **Visione, OCR ed embeddings**\* — Componenti locali opzionali che leggono immagini e risparmiano token AI | **Ricerca identità** — Controlla username pubblici, domini, stack tecnologici e tracce online in un solo passaggio |
| **Ricerca di skill** — Scopri le skill per agenti e analizzale alla ricerca di rischi prima dell'installazione | **Università e borse di studio** — Confronta atenei globali, borse, test d'ingresso e programmi di scambio |
| **Documentazione live** — Recupera documentazione aggiornata di framework, librerie e linguaggi senza stime obsolete | **Articoli, libri e brevetti** — Cerca pubblicazioni open-access legali, libri di pubblico dominio e brevetti globali |
| **Dataset aperti** — Trova dataset pubblici puliti per ricerca, analisi e machine learning | **Notizie e tendenze** — Segui notizie globali e locali, calendari economici e temi emergenti nella community |
| **Pacchetti e sicurezza** — Verifica le dipendenze, individua vulnerabilità note e pianifica aggiornamenti sicuri | **Media, musica e suoni** — Trova immagini, video, icone, brani, testi, radio ed effetti sonori gratuiti |
| **Git Intelligence** — Comprendi rapidamente repository sconosciuti con mappe architetturali e analisi delle modifiche | **Reddit e Discord** — Porta alla luce discussioni reali, criticità e server pubblici attivi |
| **SEO, GEO e AEO** — Individua lacune di posizionamento, problemi di readiness AI, parole chiave e correzioni di accessibilità | **X e Threads** — Segui conversazioni pubbliche, aggiornamenti e discussioni sui microblog |
| **Design system** — Acquisisci colori, spaziature e token da siti reali in specifiche pronte all'uso | **YouTube, IG e Facebook** — Cerca video, sottotitoli, trascrizioni e profili pubblici di creator |
| **UI e temi** — Scegli tra librerie di componenti curate, preset di temi e pattern di conversione | **Viaggi, visti e mappe** — Consulta guide ufficiali ai visti governativi ed esplora luoghi locali |
| **Font e colori** — Esplora font open source, crea scale tipografiche fluide e verifica palette accessibili | **Ricerca file** — Ispeziona in sicurezza file locali per duplicati, metadati, minacce e chat AI passate |

*\*Gli hook opzionali per **Visione, OCR ed embeddings** sono disattivati per impostazione predefinita, non includono pesi di modelli integrati e ripiegano in modo pulito se non configurati.*

---

## Benchmark

Tutti i numeri seguenti provengono dalla build di rilascio verificata **`v0.3.0`**. Dettaglio completo su 61 siti e comandi riproducibili: [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Metrica | Risultato `v0.3.0` verificato | Dettaglio |
| :--- | :--- | :--- |
| **Dimensione del binario** | **`26.916 MiB`** (`28,223,488` B) | Singolo eseguibile stripped (`bs 0.2.0`) |
| **Avvio a caldo** | **`61.28 ms`** mediana | 3 esecuzioni a caldo (`59.64`–`90.36 ms`) |
| **Ricerca live (30 query)** | **`29 / 30` (`96.67%`)** | Mediana `0.7565 s`, p95 `1.3159 s`, RSS `20.57 MiB` |
| **Fetch protetto da bot (61 siti)** | **`44 / 61` (`72.13%`)** | Mediana `1.4579 s`, p95 `5.1848 s`, RSS `41.42 MiB` |
| **Parsing HTML (`bs_5000`)** | **`1.0099 ms`** media | **`37.3×`** più veloce del riferimento Python da `37.70 ms` |
| **MCP `discover` (2 strumenti)** | **`1,022` caratteri RPC** | `~235` token (**`-96.5%`** rispetto al catalogo completo) |
| **MCP `lean` (2 strumenti)** | **`1,033` caratteri RPC** | `~247` token (modalità leggera predefinita) |
| **MCP `full --compact-schemas` (43)** | **`13,598` caratteri JSON strumenti** | `~3,400` token (`-49.6%` rispetto al catalogo completo) |
| **MCP `full` (43 strumenti)** | **`26,993` caratteri JSON strumenti** | `~6,748` token (riferimento) |
| **Test e sicurezza** | **`710` superati / `0` falliti / `0` ignorati** | `0` blocchi `unsafe`, `0` CVE note |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Confronto benchmark Beast Search v0.3.0" width="100%" />
  </picture>
</p>

### Confronto

Posizionamento oggettivo rispetto ai principali flussi open source e gestiti:

| Approccio | Beast Search (`bs`) | Flusso alternativo |
| :--- | :--- | :--- |
| **URL-to-Markdown e crawling** | Singolo binario Rust locale, zero costi a consumo, senza Docker | Le API gestite (es. Firecrawl) scambiano l'esecuzione locale con code cloud |
| **Ricerca per agenti e sintesi citata** | Ricerca multi-motore senza chiavi e report citati a 4 fasi | Strumenti API-first (es. Tavily, Exa, Perplexity) offrono indici gestiti e sintesi LLM |
| **Fetch di pagine protette** | Impersonazione TLS leggera e JS in sandbox (`41.42 MiB` picco RSS) | Browser headless (es. Crawl4AI, Playwright) avviano Chromium completo per app client-side pesanti |
| **Meta-ricerca self-hosted** | Motori integrati in un binario più supporto opzionale per SearXNG | SearXNG self-hosted offre un'interfaccia web multi-utente e un server Python via Docker |
| **Ricerca identità** | Handle, domini, stack tecnologici, RDAP, CT e verifiche IOC in un solo comando | Strumenti dedicati (es. Sherlock, Maigret, Findomain) si concentrano su singole attività di ricognizione |
| **Audit SEO, GEO e AEO** | Scoperta keyword da segnali pubblici, audit di pagina e controlli di accessibilità | Suite commerciali (es. DataForSEO, Ahrefs) aggiungono dati clickstream e grafi backlink proprietari |
| **Sicurezza delle skill per agenti** | Scansione statica e pinning anti-manomissione prima dell'installazione | Scanner enterprise (es. Snyk Agent Scan, SkillSpector) si integrano con dashboard di policy |

---

## Installazione rapida e connessione all'agente AI

### 1. Installa la CLI

```bash
# Esegui subito via npx (Node.js >= 18) o installa globalmente
npm install -g @priaansh-gupta/beast-search
bs install

# Oppure installa da crates.io (Rust 1.98+)
cargo install bs-cli
bs install

# Oppure avvia il container minimale di sola lettura
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. Connetti il tuo IDE di programmazione AI

Esegui `bs install` (o `bs install --dry-run`) per configurare i client rilevati senza toccare gli altri server MCP. Rimuovi in qualsiasi momento con `bs uninstall`.

| IDE / Agente | Configurazione |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` poi `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (TUI interattiva a selezione multipla) |

### 3. Scegli la modalità MCP

```bash
bs mcp --mode lean                         # Predefinita: search + fetch (2 strumenti)
bs mcp --mode discover                     # Meta-router su tutti i 43 strumenti (2 strumenti, -96.5% caratteri)
bs mcp --mode full --compact-schemas       # Tutti i 43 strumenti compressi (-49.6% caratteri)
bs mcp --mode full                         # Catalogo completo da 43 strumenti
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Ogni errore restituisce un involucro strutturato auto-riparante (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) così sia le persone sia gli agenti AI possono recuperare correttamente al tentativo successivo.

---

## Architettura

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Architettura del workspace Rust a 14 crate di Beast Search" width="100%" />
</p>

---

## Catalogo funzionalità e documentazione

Ogni funzionalità dispone della propria **Panoramica marketing**, **Riferimento tecnico**, **diagramma Mermaid** ed esempi CLI/MCP pronti da copiare in **[`docs/README.md`](../../docs/README.md)** (`62` guide):

| Categoria | Guide | Flussi principali |
| :--- | :---: | :--- |
| **Web di base, ricerca e configurazione** | `12` | Ricerca web, stealth fetch, estrazione Markdown, crawl e mappa del sito, DAG batch, ricette di workflow (`recipes/*.json`), ricerca approfondita, overlay personalizzati, SDK |
| **Sviluppo, sicurezza e design** | `11` | Documentazione live, architettura git, audit pacchetti, sicurezza skill, ricerca identità, audit SEO/GEO/AEO, design system, UI, font, colori, API e piani gratuiti |
| **Dati, commercio e scoperta** | `30` | Shopping e coupon, prospect pubblici (`prospects`), ricerca legale (`legal`), richiami e sicurezza alimentare (`safety`), calcolatori eventi (`events-calc`), lavoro, startup, investitori, sovvenzioni, sponsor, università e borse, viaggi e visti, articoli, libri, brevetti, dataset, notizie, community, musica e SFX, media, mappe e piattaforme social |
| **File locali, MCP e operazioni** | `9` | Intelligence su file in sola lettura, monitoraggio prezzi e modifiche (`watch`), cronologia sessioni AI, modalità server MCP, skill per agenti, installer, benchmark, aggiornamento automatico, shell interattiva |

---

## SDK e pacchetti

Integra Beast Search direttamente nelle tue app, nei tuoi agenti o nelle pipeline CI — stesso binario, client tipizzati, nessun lock-in:

| Ecosistema | Pacchetto | Ideale per |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([guida](../../docs/sdk.md)) | Builder nativi tipizzati, hook, webhook sicuri SSRF o integrazione diretta dei crate |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | Pipeline AI, flussi dati e configurazione opzionale del sidecar locale |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Servizi Node.js, app web e toolchain per agenti (ESM e CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | Servizi backend leggeri che incapsulano la CLI `bs` locale |
| **npm CLI** | `@priaansh-gupta/beast-search` | Installazione immediata con verifica SHA-256 automatica (senza toolchain Rust) |

---

## Sicurezza, privacy e licenza

- **Sicurezza della memoria e delle dipendenze:** `#![forbid(unsafe_code)]` su tutti i 14 crate del workspace e in `bs-cli/src/main.rs` (`0` blocchi `unsafe {`); `cargo-audit` segnala **`0` CVE** (vedi [`SECURITY.md`](../../SECURITY.md) per la nota sulle dipendenze transitive non più mantenute).
- **SSRF e pinning DNS:** Rifiuta schemi non HTTP(S), credenziali incorporate, `localhost`, IPv4 e IPv6 privati/loopback/link-local/CGNAT/ULA, NAT64 e 6to4; blocca gli IP verificati e ricontrolla ogni reindirizzamento (`MAX_REDIRECTS = 5`).
- **Sandbox QuickJS-NG offline:** Heap da `16 MiB`, stack da `256 KiB`, interruzione a `5s`; zero accesso a filesystem, rete, processi o variabili d'ambiente.
- **Protezione visti ufficiali anti-spoofing:** `bs visas` limita i portali ai domini governativi ufficiali verificati ed evita tariffe obsolete cablate nel codice.
- **`bs local` in sola lettura:** Disabilitato in sicurezza in MCP se `allow_local_roots` non è configurato esplicitamente; blocca `.git`, `.ssh`, `.env*` e file di credenziali.
- **BYOK opzionale solo per social:** I segreti vengono oscurati nei log `Debug`, i template `${...}` non impostati ripiegano in modalità anonima e i profili personali del browser non vengono mai letti o automatizzati.
- **Licenza:** Pubblicato con licenza **[`AGPL-3.0-only`](../../LICENSE)**. È disponibile una **Doppia licenza commerciale** per le organizzazioni che non possono adottare `AGPL-3.0-only` (vedi [`CLA.md`](../../CLA.md)). Le attribuzioni di terze parti `CC BY 4.0` si trovano in [`NOTICE`](../../NOTICE).

---

[Contribuire](../../CONTRIBUTING.md) · [Codice di condotta](../../CODE_OF_CONDUCT.md) · [Politica di sicurezza](../../SECURITY.md) · [Accessibilità](../../ACCESSIBILITY.md) · [FAQ](../../FAQ.md) · [Changelog](../../CHANGELOG.md) · [CLA](../../CLA.md) · [Indice LLM](../../llms.txt) · [Riferimento LLM completo](../../llms-full.txt)
