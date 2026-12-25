# Domande frequenti su Beast Search (`bs`)

Riferimento diretto e orientato alle risposte per sviluppatori, team e agenti AI che utilizzano Beast Search (`bs`) `v0.4.0`.

Torna a: [README.md](../../README.md) · [Indice documentazione](../../docs/README.md) · [Funzionalità](../../FEATURES.md) · [Benchmark](../../BENCHMARKS.md) · [Installazione](../../INSTALLATION.md)

---

## 1. Installazione e runtime

### Come installo Beast Search (`bs`) con `npx`, `npm`, `cargo` o Docker?

Esegui `npx @priaansh-gupta/beast-search` (Node.js 18+) per avviare subito la procedura guidata interattiva `bs install`. Puoi anche installare globalmente via `npm install -g @priaansh-gupta/beast-search`, compilare da sorgente con `cargo install bs-cli` (Rust 1.98+), scaricare un archivio statico da GitHub Releases o eseguire `ghcr.io/priaansh-gupta/beast-search:latest`. Vedi [INSTALLATION.md](../../INSTALLATION.md).

### `bs` richiede Python, Node.js, Deno, Docker o Chromium in esecuzione?

No. Il binario `bs` compilato è autonomo e funziona senza Python, Node.js, Deno, Docker o Chromium headless. Usa impersonazione TLS BoringSSL e una sandbox QuickJS-NG offline isolata.

### Quanto pesa il binario di rilascio di `bs` e quanto è rapido l'avvio a caldo?

Il binario `bs.exe` (`v0.4.0`) stripped con Fat-LTO pesa `27.774 MiB` (`29,123,072` byte) con un avvio a caldo mediano di `93.57 ms` (`bs --version`, 5 esecuzioni tra `86.45` e `130.43 ms`).

### Quali IDE di programmazione AI e client MCP configura automaticamente `bs install`?

Rileva e configura Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline e Zed.

### Come posso visualizzare in anteprima le modifiche con `bs install --dry-run`?

Esegui `bs install --dry-run` (o `bs install-mcp --dry-run`) per stampare le voci MCP che verrebbero aggiunte o aggiornate senza scrivere alcun file.

### Come disinstallo `bs` senza modificare altri server MCP?

Esegui `bs uninstall` (alias `bs uninstall-mcp`). Rimuove solo la voce `beast-search` da ogni configurazione lasciando intatti tutti gli altri server MCP.

### Come eseguo il container GHCR minimale di sola lettura per `bs mcp`?

Esegui `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`. Aggiungi `--mode discover` per la scoperta progressiva di tutti i 45 strumenti.

### Come verifico e installo gli aggiornamenti con `bs update --check`?

Esegui `bs update --check` per controllare l'ultima release e i checksum senza modificare il binario. Esegui `bs update` per scaricare e sostituire il binario verificato.

---

## 2. Promessa zero-key e BYOK opzionale

### Quali comandi di Beast Search funzionano gratuitamente senza chiavi API?

Meta-ricerca web di base, stealth fetch, estrazione, crawl, map, ricerca approfondita a 4 fasi, `Shopping e coupon` (`bs shop`, `bs deals`), scansione di sicurezza delle skill, `jobs`, `Ricerca identità` (`bs hunter`/`bs osint`), documentazione per sviluppatori, audit dei pacchetti, `Articoli, libri e brevetti` (OA legali), dataset, `Università e borse di studio`, `Viaggi, visti e mappe`, `Startup, investitori e sovvenzioni`, `Eventi, fornitori e sponsor`, 258 feed di notizie, `Media, musica e suoni` senza chiavi, `Font e colori`, specifiche di design, audit `SEO`/`GEO`/`AEO`/`a11y` e intelligence su file locali in sola lettura.

### Quando servono i token BYOK opzionali?

Non sono mai obbligatori per ricerca o fetch di base. Servono solo per copertura autenticata più profonda su piattaforme social restrittive (X, LinkedIn, Instagram, TikTok, Reddit OAuth) o provider media commerciali opzionali (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab).

### Come passo chiavi social e media opzionali in sicurezza?

Usa i campi mascherati nativi dell'host (`mcpb/manifest.json` `user_config`, `.claude-plugin/plugin.json` `userConfig`, `.cursor-plugin/plugin.json` `variables`) o variabili d'ambiente locali. Non incollare mai chiavi API, cookie o OTP nella chat LLM.

### Cosa succede se un token `${VAR}` opzionale non è impostato nella configurazione MCP?

Viene ignorato e Beast Search ripiega automaticamente sulla modalità anonima/zero-key.

### `bs` oscura segreti e cookie nei log di debug?

Sì. Tutti i token, le chiavi API e i cookie sono sostituiti con `[REDACTED]` nei log `Debug` e nella diagnostica.

### `bs` legge, modifica o automatizza il mio profilo browser personale?

No. I cookie di sessione sono solo opt-in tramite `--cookie-file` o variabili d'ambiente esplicite.

### Come funzionano gli overlay `sources/` e l'importazione OPML 2.0?

Beast Search supporta **14 overlay `sources/` sicuri** per aggiungere feed RSS, bacheche lavoro e directory senza ricompilare, oltre all'importazione **OPML 2.0** in `bs news`. Vedi [docs/sources.md](../../docs/sources.md).

---

## 3. Modalità MCP, budget di contesto ed `ErrorEnvelope`

### Qual è la differenza tra `lean`, `discover`, `full` e `custom`?

- `--mode lean` *(predefinita)*: espone solo `search` e `fetch`.
- `--mode discover`: espone `search_tools` e `call_tool` come meta-router dinamico su tutti i **45** strumenti.
- `--mode full`: espone tutti i **45** strumenti direttamente (aggiungi `--compact-schemas` per accorciare le descrizioni).
- `--mode custom --tools <list>`: espone solo l'elenco consentito specificato.

### Quanto risparmia `discover` rispetto a `full`?

`discover` usa `2` strumenti e `1,022` caratteri RPC (`941` JSON strumenti, `~235` token) — una riduzione del **`-96.3%`** rispetto a `full` (`43` strumenti, `25,680` caratteri RPC, `~6,400` token). `lean` usa `2` strumenti e `1,033` caratteri RPC (`~247` token).

### Come evita `discover` il sovraccarico al Turno 0?

Anziché caricare 43 schemi JSON in ogni prompt, annuncia solo `search_tools` e `call_tool`. L'agente cerca e invoca gli strumenti solo quando servono.

### Quando usare `bs mcp --mode full --compact-schemas`?

Quando il client non gestisce facilmente un meta-router ma vuoi tutti i 45 strumenti visibili a metà costo in token (`12,952` caratteri RPC, **`-49.7%`**).

### Come abilito solo strumenti specifici con `--mode custom`?

Passa `--mode custom --tools search,fetch,docs,pkg,research` da CLI oppure imposta `mcp_mode = "custom"` e `enabled_tools = [...]` in `config.toml`.

### Come eseguo `bs mcp` su Streamable HTTP con autenticazione Bearer e controlli `Host`/`Origin`?

Esegui `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. L'endpoint `/mcp` applica un limite body di `1 MiB`, rate limiting (`120` richieste ogni `60` secondi per IP), controlli DNS-rebinding `Host`/`Origin` e autenticazione Bearer.

### Cosa succede quando una risposta MCP supera il limite di contesto?

L'output viene compattato e salvato in un file spill locale (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) con indicazione `[Truncated — Full output saved: <path>]`.

### Cos'è `ErrorEnvelope` e come consente il recupero automatico?

In caso di errore `bs mcp` restituisce `isError: true` con un `ErrorEnvelope` strutturato per consentire il recupero in un solo tentativo.

### Quali campi di `ErrorEnvelope` guidano i tentativi automatici?

`code`, `message`, `retryable`, `did_you_mean`, `retry_example` e `hint`.

### Come fanno `--text-only`, `--max-chars`, `--budget-tokens` e `--wrap-untrusted` a risparmiare token?

Rimuovono formattazione superflua, troncano in sicurezza su UTF-8 e blocchi di codice, e racchiudono il testo esterno in tag di delimitazione contro prompt injection.

---

## 4. Ricerca web e fetch protetto da bot

### Quali motori combina `bs search` e come classifica RRF (`k=60`)?

Interroga in parallelo DuckDuckGo (con fallback Lite), Bing, Yahoo, Startpage, Mojeek, Wikipedia e `BS_SEARXNG_URL` opzionale; poi deduplica, rimuove tracker, filtra `site:` e fonde i risultati con Reciprocal Rank Fusion (`k=60`).

### Quanto è precisa la ricerca live in `bs bench --search`?

Nell'esecuzione verificata `v0.4.0`, **`29 / 30` (`96.67%`)** query superate con mediana `0.7565 s`, p95 `1.3159 s`, RSS `20.57 MiB`.

### Posso collegare la mia istanza SearXNG via `BS_SEARXNG_URL`?

Sì. Imposta `BS_SEARXNG_URL=http://127.0.0.1:8888`.

### Come gestisce `bs fetch` il fingerprinting TLS/HTTP2 senza Chromium?

Usa identità client BoringSSL TLS/HTTP2 (`--preset`) direttamente da Rust, evitando centinaia di MiB di RAM per scheda.

### Quali tassi di successo ottiene `bs bench --bots`?

**`44 / 61` (`72.13%`)** siti superati con mediana `1.4579 s`, p95 `5.1848 s`, RSS `41.42 MiB`. Dettaglio: Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`.

### Come risolve offline `bs fetch` sfide Anubis PoW o JS leggere?

Con un risolutore SHA-256 Proof-of-Work in puro Rust (`pow_challenge.rs`) e un runtime QuickJS-NG offline integrato.

### Quali sono i limiti di sicurezza della sandbox QuickJS-NG offline?

Heap da `16 MiB`, stack da `256 KiB`, timeout da `5 s`, zero accesso a filesystem, rete o processi.

### Come estrae Markdown, testo o riferimenti `@eN` `bs fetch --preset`?

Negozia risposte Markdown, usa parsing HTML in puro Rust (`bs_5000`: media `1.1084 ms`, `34.0×` più veloce di Python `37.70 ms`), supporta selettori CSS e genera riferimenti `@eN`.

### Come evitano crawl infiniti `bs crawl` (`redb` spill) e `bs map`?

`bs crawl` usa spill su disco `redb`, `AutoThrottle` e rispetto di `robots.txt` (RFC 9309). `bs map` scopre URL tramite `/llms.txt`, `/robots.txt` e sitemap XML.

### Come funzionano protezione SSRF, pinning DNS e validazione dei redirect?

Blocca schemi non HTTP(S), credenziali incorporate, `localhost`, IP privati/loopback/link-local/CGNAT/ULA, NAT64 e 6to4; blocca l'IP validato e ricontrolla ogni reindirizzamento (`MAX_REDIRECTS = 5`).

---

## 5. Ricerca approfondita e router a 4 fasi

### Come esegue `bs research` la ricerca a 4 fasi senza API LLM?

(1) classificazione intento e pianificazione query, (2) ricerca/fetch multi-sorgente concorrente, (3) deduplicazione, ranking ed espansione a 2 hop, (4) sintesi delle evidenze con citazioni `[1]..[N]`.

### Cosa sono `ResearchIntent` e `FreshnessWindow` (`24h..5y`)?

Adattano il ranking all'intento della query e applicano una curva di decadimento temporale da `24h` a `5y`.

### Come combina `score_with_confidence` RRF, corroborazione e autorità del dominio?

Unisce RRF (`k=60`), bonus di corroborazione tra domini indipendenti, rilevanza lessicale BM25F + `q-log` e autorità del dominio.

### Cosa segnala `FallbackMeta` se le prove sono scarse o contrastanti?

Registra esplicitamente quali fallback sono stati eseguiti e dove è diminuita la confidenza.

### Come genera l'espansione a 2 hop le citazioni `[1]..[N]`?

Segue i link in uscita ad alto segnale, verifica i passaggi a supporto ed emette citazioni numerate mappate agli URL originali.

### Come vengono gestite fonti contrastanti e URL duplicati?

Con deduplicazione MinHash, riordinamento MMR per la diversità e affiancamento delle affermazioni contrastanti.

### Come limito la dimensione dell'output con `--depth` e `--budget-tokens`?

`--depth <N>` limita lo sforzo di espansione e `--budget-tokens <N>` adatta il report alla finestra di contesto.

### Quando usare `bs search-batch` o `bs batch` DAG invece di `bs research`?

Usa `bs search-batch` per query indipendenti in parallelo e `bs batch` per orchestrare fino a `32` passaggi dipendenti tramite `$prev.<id>`.

---

## 6. Sidecar AI locali opzionali (`Visione, OCR ed embeddings`)

### Il binario `bs` include pesi di modelli?

No. **Zero pesi inclusi** e zero sidecar obbligatori.

### Come restano disattivati per impostazione predefinita gli hook `local_ai`?

`local_ai.tier` è impostato su `off` in `config.toml` e `schema/beast-v1.json`.

### Come si configurano `extract_model_path` o `vision_model_path`?

Impostali nella configurazione `local_ai` o nel builder SDK se usi un tuo sidecar locale compatibile.

### Quando si attiva il flag `ocr_mobile`?

Solo quando l'estrazione testuale in puro Rust restituisce vuoto su PDF scansionati o pagine di immagini (disattivato di default).

### Quali 7 lingue supporta l'hook opzionale `compact_stt` solo CPU?

`en`, `es`, `fr`, `de`, `it`, `pt` e `nl`.

### I sidecar locali richiedono binding C FFI nel binario Rust principale?

No. Tutti i 14 crate mantengono `#![forbid(unsafe_code)]`.

### `bs` resta funzionante al 100% senza sidecar AI?

Sì.

---

## 7. Sicurezza delle skill e supply chain

### Quali minacce rileva staticamente `bs skill-search`?

Prompt injection (`PI-001..003`), contrabbando Unicode (`UNI-001..004`), esfiltrazione di segreti (`EXFIL-001..003`), esecuzione shell/eval pericolosa (`EXEC-001..005`), avvelenamento di strumenti MCP (`MCP-001..004`), typosquatting e problemi di licenza SPDX (`SUP-001..003`).

### Come rileva avvelenamento MCP e prompt injection nascosti?

Ispeziona `SKILL.md`, script, commenti HTML nascosti e descrizioni `mcp.json`, restituendo prove `file:line`.

### Rileva il contrabbando Unicode (zero-width, bidi, omoglifi)?

Sì, tramite le regole `UNI-001..004`.

### Come funzionano punteggio `0..=100` e verdetti `Safe`/`Caution`/`DoNotInstall`?

Aggrega le gravità pesate in un punteggio deterministico `0..=100` e assegna uno dei tre verdetti.

### Come prevengo rug pull con `--pin` e `--verify-pin`?

Esegui `bs skill-search <target> --pin skill.pin.json` per salvare uno snapshot SHA-256 e `--verify-pin skill.pin.json` per verificare eventuali modifiche.

### Quali limiti proteggono da zip bomb e path traversal?

Lettura limitata a `16 MiB` con rifiuto di `../`, percorsi assoluti, lettere di unità Windows e byte null.

### Può scansionare directory locali, `.zip`, `mcp.json` e repository GitHub?

Sì.

### Controlla typosquatting e licenze SPDX?

Sì, tramite le regole `SUP-001..003`. Vedi [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. Lavoro e career intelligence

### Come interroga `bs jobs` 533 aziende su 10 API ATS senza chiavi?

Interroga in parallelo gli endpoint JSON pubblici senza autenticazione su Greenhouse, Lever, Ashby e altre piattaforme ATS.

### Quali feed remoti e bacheche regionali sono inclusi?

8 feed remoti live e 109 bacheche regionali/globali.

### Come funziona la ricerca LinkedIn Guest Jobs senza cookie?

Interroga in modo anonimo l'endpoint pubblico Guest Jobs di LinkedIn senza cookie né credenziali.

### È possibile abbinare un CV o confrontare le esecuzioni?

Sì.

### Come calcola il punteggio di autenticità degli annunci?

Valuta origine ATS, corrispondenza dominio aziendale, segnali di ripubblicazione ed età dell'annuncio.

### Posso filtrare per lavoro remoto, ruolo o paese?

Sì.

### Come aggiungo bacheche personalizzate tramite `sources/`?

Inserisci una voce JSON/TOML nella directory `sources/`. Vedi [docs/jobs.md](../../docs/jobs.md).

---

## 9. `Ricerca identità` (`bs hunter` / `bs osint`) e ricognizione domini

### Come si confronta `bs hunter` (`bs osint`) con Sherlock, Maigret e Findomain?

Riunisce enumerazione username, scoperta passiva sottodomini, fingerprinting tecnologico, RDAP e controlli IOC in un unico binario Rust senza chiavi.

### Quante firme handle e impronte Wappalyzer sono integrate?

**480 firme handle** e **60 impronte tecnologiche compatibili con Wappalyzer**.

### Quali fonti passive di Certificate Transparency usa?

Interroga log CT pubblici passivi senza inviare traffico invasivo all'infrastruttura di destinazione.

### Come riduce i falsi positivi con filtro soft-404 e hash favicon?

Convalida il corpo della risposta rispetto a pattern soft-404 e calcola hash favicon anziché fidarsi del solo HTTP 200.

### Supporta IANA RDAP e punteggio di domain pivot?

Sì.

### Cos'è la modalità IOC di TweetFeed v1?

Recupera indicatori pubblici di minaccia (IP, domini, URL, hash) da TweetFeed v1 senza chiavi API.

### È passivo/sola lettura e protetto da SSRF?

Sì.

### Come eseguo `bs hunter` in modalità JSON per CI o SOC?

Aggiungi `--json` a `bs hunter <target>`. Vedi [docs/hunter.md](../../docs/hunter.md).

---

## 10. `Università e borse di studio`, `Viaggi, visti e mappe` e `Articoli, libri e brevetti`

### Quali sottocomandi offre `bs academia`?

`uni`, `scholarships`, `tests`, `exchanges` e `visa`. Vedi [docs/academia.md](../../docs/academia.md).

### Come confronto università con `bs academia uni`?

Esegui `bs academia uni --compare` per il confronto affiancato con classificazione pubblico/privato da Wikidata.

### È possibile esportare le scadenze borse in `.ics`?

Sì.

### Quanti portali ufficiali per visti studenteschi include `bs academia visa`?

**10 portali governativi ufficiali**, inclusa l'API JSON live di GOV.UK.

### Come copre `bs visas --country <ISO2>` 15 portali ufficiali e 8 tipi di visto?

Indirizza direttamente a **15 portali governativi ufficiali** su **8 tipologie di visto**. Vedi [docs/visas.md](../../docs/visas.md).

### Come protegge `bs visas` il controllo anti-spoofing?

Ogni URL restituito viene validato contro una allowlist di suffissi governativi ufficiali.

### `bs papers` supporta `--extract` e `--download` OA legali?

Sì, esclusivamente per PDF/preprint open-access legali, senza mai aggirare paywall.

### Quali librerie legali di pubblico dominio e OA alimentano `bs books`?

Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex e Google Books (`free-ebooks`). Vedi [docs/books.md](../../docs/books.md).

### Quali provider alimentano `bs maps --preset`?

OpenStreetMap Nominatim e Overpass (zero chiavi) più supporto opzionale per URL Google Maps. Vedi [docs/maps.md](../../docs/maps.md).

---

## 11. `Startup, investitori e sovvenzioni` e sponsor

### Quali modalità supporta `bs startups --mode`?

`launches`, `funding`, `funded`, `launch`, `sponsors` e `investors`. Vedi [docs/startups.md](../../docs/startups.md).

### Come interroga `bs investors` SEC EDGAR Form D/C e Form ADV senza chiavi?

Interroga direttamente i documenti pubblici SEC EDGAR e i link IARD/SEC AdviserInfo `Form ADV`. Vedi [docs/investors.md](../../docs/investors.md).

### Quali limiti di frequenza e User-Agent si applicano a SEC EDGAR?

Un limitatore da `110 ms` tra le richieste e un header `User-Agent` identificativo conforme.

### Quali directory pubbliche di investitori sono indicizzate?

OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal e l'overlay `investors`.

### Come trova sponsor `bs sponsors`?

Combina OpenCollective GraphQL v2, GitHub Sponsors HTML pubblico, JSON-LD degli eventi e ProPublica Nonprofit Explorer v2 (Form 990). Vedi [docs/sponsors.md](../../docs/sponsors.md).

### Dove si trovano crediti startup e sovvenzioni (`bs free`)?

In `bs free`, con `--stack` e `--compare`. Vedi [docs/free.md](../../docs/free.md).

### Come gestisce `bs shop` ricerca prodotti, codici a barre, cambi e link viaggio?

Interroga Open Food/Products/Beauty/Pet Food Facts, Open Prices, Wikidata `wdt:P3962` e converte valute con Frankfurter FX (`24h` TTL). Vedi [docs/shop.md](../../docs/shop.md).

### Come trova offerte `bs deals` bloccando le coupon farm SEO?

Interroga CheapShark, RSS di OzBargain/DealNews, URL ufficiali di sconto e Reddit; filtra i domini spam con `BLOCKED_COUPON_FARM_DOMAINS`. Vedi [docs/deals.md](../../docs/deals.md).

### Quali dataset `CC BY 4.0` alimentano `bs free` e `bs startups --mode launch`?

`curated startup credits catalog` e `curated launch directory catalog`. Vedi [NOTICE](../../NOTICE).

### Come consiglia `bs free --stack` uno stack a costo zero?

Seleziona provider gratuiti complementari per hosting, database, auth, storage, email e monitoraggio.

---

## 12. Notizie, `Media, musica e suoni` ed `Eventi e community`

### Quanti feed RSS/Atom e paesi sono integrati in `bs news`?

**258** feed RSS/Atom verificati in **32 paesi**, oltre a temi globali, Hacker News, Lobsters, Product Hunt e Dev.to.

### Include l'importazione OPML 2.0 e il calendario economico Forex Factory?

Sì. Vedi [docs/news.md](../../docs/news.md).

### Come cerca `bs media` fonti senza chiavi?

Wikimedia Commons, Openverse, NASA Library, Internet Archive, Met Museum CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVG) e Poly Haven CC0.

### Cosa supporta `bs music`?

MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB (testi), Radio Browser, Wikidata e Openverse Audio. Vedi [docs/music.md](../../docs/music.md).

### Come gestisce `bs music --kind sfx` gli avvisi di licenza come BBC RemArc?

Mostra avvisi espliciti per contenuti non commerciali o soggetti a restrizioni.

### Quali piattaforme scopre `bs communities` senza aggirare Turnstile?

`Reddit & Discord`, Threads, WhatsApp Channels, Facebook Groups, `X & Threads`, Lemmy, Matrix, Slack e forum web. Vedi [docs/communities.md](../../docs/communities.md).

### Come misurano trend e `DemandSummary` `bs doomscroll` e `bs intent`?

Aggregano segnali da Reddit, Notizie, YouTube, GitHub e X ed estraggono bisogni ricorrenti con un `DemandSummary`.

### Come recupera i sottotitoli multilingue `bs youtube --list-tracks`?

Elenca istantaneamente tutte le tracce di sottotitoli pubbliche senza scaricare il video.

### Quali fonti senza chiavi usa `bs reddit`?

PullPush e Arctic Shift; in caso di limiti severi può apparire l'avviso `auth_required`.

---

## 13. Piattaforme social e privacy BYOK

### Quali comandi social funzionano pubblicamente senza login?

`bs x`, `bs linkedin`, `bs insta`, `bs facebook` e `bs tiktok`.

### Perché i login wall restituiscono risultati parziali in modalità anonima?

Per restituire dati pubblici disponibili con avvisi espliciti invece di output vuoti o aggiramenti dell'autenticazione.

### Come funzionano `--cookie-file` e `--cdp-url` senza toccare profili personali?

Usano solo un file esportato da te o un'istanza browser avviata e controllata da te.

### Perché TikTok è segnalato come bloccato in India?

Per blocco ISP/normativo locale; `bs tiktok` lo segnala chiaramente e ripiega su snippet pubblici validati per dominio.

### Come usa `bs x` FxTwitter e gli embed di syndication?

Quando le pagine anonime mostrano il login wall, ripiega su endpoint pubblici FxTwitter e syndication. Vedi [docs/x.md](../../docs/x.md).

### Come evitano risultati falsi le query `site:`?

Applicano una corrispondenza rigorosa agli host canonici (`x.com`, `linkedin.com`, `instagram.com`, `facebook.com`, `tiktok.com`).

### Come proteggono i token i campi mascherati nativi dell'host?

Li archiviano in sicurezza fuori dalla cronologia dei prompt e dai file del repository.

---

## 14. `Git Intelligence`, documentazione, pacchetti, design, `Font e colori` e audit

### Cosa genera `bs git --arch` con Personalized PageRank a 4 livelli?

Una mappa simbolica a 4 livelli (`alpha=0.85`, `25` iterazioni) adattata a `--budget-tokens`.

### Cosa include `bs git --advise`?

Trade-off architetturali, CAP/PACELC, modalità di guasto, stima QPS/storage/egress, ADR di 1 pagina e diagramma Mermaid. Vedi [docs/git.md](../../docs/git.md).

### Quali forge git supporta oltre a GitHub?

GitLab, Codeberg/Gitea e repository locali.

### Come funzionano `bs docs --llms`, `--diff` e `--stackoverflow`?

Recuperano `/llms-full.txt`/`/llms.txt`, confrontano versioni diverse della documentazione e cercano su Stack Exchange senza chiavi. Vedi [docs/docs.md](../../docs/docs.md).

### Quali ecosistemi controlla `bs pkg --upgrade-plan`?

**12 registry** e **9 famiglie di manifest/lockfile**, con OSV, semver, SPDX, typosquatting e SBOM. Vedi [docs/pkg.md](../../docs/pkg.md).

### Cosa fanno `bs design --lint`, `--export dtcg|css|tailwind` e `--breakpoints`?

Estraggono e validano specifiche `DESIGN.md` ed esportano token in W3C DTCG JSON, CSS o Tailwind v4. Vedi [docs/design.md](../../docs/design.md).

### Quante librerie UI, temi e framework CRO ci sono in `bs ui`?

**156 librerie UI** (`782` voci), **50 temi** e **23 framework CRO** ricercabili localmente. Vedi [docs/ui.md](../../docs/ui.md).

### Quanti font ci sono in `bs fonts --fontsource`?

**113 font curati** e oltre **`1,700+`** font Fontsource (cache di 24 ore). Vedi [docs/fonts.md](../../docs/fonts.md).

### Come estrae palette PNG in sicurezza `bs colors --from-image`?

Decodifica PNG in puro Rust con **protezione inflate da `32 MiB`**.

### Come funzionano `bs colors --combos` (WCAG/APCA) e `--shadcn`?

Verificano il contrasto WCAG 2.1/APCA e generano variabili CSS `shadcn/ui`. Vedi [docs/colors.md](../../docs/colors.md).

### Come esegue `bs audit --keywords` la scoperta a 4 segnali senza API a pagamento?

Combina autocompletamento pubblico, classificazione domande, clustering SERP, visualizzazioni Wikimedia REST e gap H1–H3.

### Quali controlli esegue `bs audit --a11y` con le 125+ regole SEO/GEO/AEO?

125+ regole SEO, PageRank `redb`, `/llms.txt`, bot AI, JSON-LD, CRO e verifiche HTML statiche per l'accessibilità. Vedi [docs/audit.md](../../docs/audit.md).

---

## 15. Intelligence file locali e ricerca sessioni AI

### `bs local` (`bs find`) è solo lettura e disattivato di default in MCP?

Sì, **100% sola lettura**; di default `features.local.enabled = false` e `allow_local_roots` è vuoto.

### Come abilito `allow_local_roots` in sicurezza in `config.toml`?

Esegui `bs config set allow_local_roots "/path/to/repo"` e `bs config set features.local.enabled true`, oppure usa `--allow-local-root <PATH>`.

### Quali percorsi sensibili sono bloccati?

`.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `.env*`, `credentials*`, `secrets.json`/`.yaml`/`.yml`, chiavi private SSH, `authorized_keys`, `known_hosts` e file `.pem`/`.key`/`.p12`/`.pfx`/`.kdbx`.

### Cosa controlla `bs local --props`?

Timestamp ISO-8601 UTC, flag file, SHA-256 streaming (`64 MiB`), anteprima UTF-8 `2 KiB` e rilevamento spoofing MIME tramite magic byte.

### Può ispezionare archivi, cercare duplicati o scansionare tutte le unità?

Sì, in sola lettura: `--list-archive <PATH>`, `--duplicates` e `--all-drives`.

### Cosa esegue `bs local --scan`?

Scansione euristica/a firme in puro Rust con regole stile YARA e badge di stato git.

### Quali 9 strumenti di coding AI cerca `bs local --sessions`?

Claude Code, Claude Desktop, OpenAI Codex, Cursor, Antigravity, Pi, Prime Agent, Google AI Studio e Gemini CLI. Vedi [docs/local.md](../../docs/local.md).

---

## 16. Licenza, SDK e risoluzione problemi

### Che licenza usa Beast Search e come richiedo la doppia licenza commerciale?

**`AGPL-3.0-only`** ([LICENSE](../../LICENSE)). Le organizzazioni che non possono adottarla possono richiedere una **Doppia licenza commerciale** (vedi [CLA.md](../../CLA.md)).

### Quali attribuzioni `CC BY 4.0` sono documentate in `NOTICE` e `CLA.md`?

[NOTICE](../../NOTICE) documenta `curated startup credits catalog` e `curated launch directory catalog`.

### Quali SDK sono inclusi?

- **Rust:** `crates/bs-sdk`
- **Python:** `sdk/python/` (`beast-search`)
- **TypeScript:** `sdk/ts/` (`@priaansh-gupta/beast-search-sdk`)
- **Go:** `sdk/go/`

### Tutti i 14 crate Rust impongono `#![forbid(unsafe_code)]` con 0 blocchi `unsafe`?

Sì, con `918` test superati / `0` falliti / `0` ignorati e `0` CVE (`cargo-audit`).

### Perché `bs search` può mostrare `cooldown (CAPTCHA)` o `HTTP 429`?

I motori limitano temporaneamente le query ripetute; Beast Search gestisce automaticamente il cooldown e usa gli altri motori attivi.

### Come risolvo gli avvisi `auth_required` su Reddit o provider media opzionali?

Usa le fonti gratuite predefinite o aggiungi un token BYOK opzionale.

### Perché alcuni siti protetti (Imperva, Fastly) falliscono ancora in `bs fetch`?

Beast Search rifiuta intenzionalmente di aggirare CAPTCHA interattivi. Per i siti di tua proprietà o autorizzati usa `--cdp-url` o un'API ufficiale.

### Come diagnostico problemi con `bs bench --smoke` o `bs config show`?

Esegui `bs config show` per la configurazione attiva e `bs bench --smoke` per verificare l'avvio.

### Come eseguo CI offline o dietro proxy?

Usa `--json` con comandi locali e imposta `HTTP_PROXY`/`HTTPS_PROXY`.

---

## 17. Confronto (panoramica open source neutrale)

### Come si confronta con Firecrawl?

Firecrawl offre API cloud e stack Docker a crediti. Beast Search offre URL-to-Markdown locale in un singolo binario Rust da `27.774 MiB` (`AGPL-3.0-only`) senza chiavi, Docker o costi per pagina.

### Come si confronta con Tavily?

Tavily è un'API di ricerca ospitata con chiave e prezzi a consumo. Beast Search esegue meta-ricerca RRF (`k=60`) e ricerca citata a 4 fasi in locale.

### Come si confronta con Exa?

Exa offre API semantiche gestite con chiave. Beast Search punta su ricerca locale zero-key e routing MCP ultra-compatto (`discover`: `2` strumenti, `1,022` caratteri RPC, `-96.3%`).

### Come si confronta con Perplexity Deep Research?

Perplexity usa LLM ospitati e recupero cloud. Beast Search offre un router a 4 fasi in puro Rust locale senza costi LLM.

### Come si confronta con Crawl4AI o Playwright?

Crawl4AI/Playwright richiedono Python/Node e Chromium headless. Beast Search usa BoringSSL TLS e QuickJS-NG con soli `41.42 MiB` di RSS sul benchmark da 61 siti.

### Come si confronta con SearXNG self-hosted?

SearXNG richiede di solito Docker e Python. Beast Search è un singolo binario statico e supporta comunque il collegamento a SearXNG tramite `BS_SEARXNG_URL`.

### Come si confronta con Sherlock, Maigret e Findomain?

`bs hunter` include `480` firme handle, `60` impronte Wappalyzer, CT passivo, IANA RDAP e TweetFeed IOC nello stesso binario `bs`.

### Come si confronta con DataForSEO o Ahrefs?

`bs audit --keywords` non sostituisce database di backlink a pagamento ma offre scoperta keyword a 4 segnali gratuita e analisi dei gap H1–H3.

### Come si confronta con Snyk Agent Scan, SkillSpector o mcp-scanner?

`bs skill-search` include controlli statici senza esecuzione, punteggio di rischio `0..=100`, prove `file:line` e verifica SHA-256 `--pin` / `--verify-pin`.
