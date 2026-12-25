# Beast Search (`bs`) Häufig gestellte Fragen (FAQ)

Direkte, lösungsorientierte Referenz für Entwickler, Teams und KI-Agenten, die Beast Search (`bs`) `v0.4.0` nutzen.

Zurück zu [README.md](../README/de.md) · [Doku-Index](../../docs/README.md) · [Funktionen](../../FEATURES.md) · [Benchmarks](../../BENCHMARKS.md) · [Installation](../../INSTALLATION.md)

---

## 1. Installation & Laufzeit

### Wie installiere ich Beast Search (`bs`) mit `npx`, `npm`, `cargo` oder Docker?

Führe `npx @priaansh-gupta/beast-search` (Node.js 18+) aus, um sofort zu starten und den interaktiven `bs install`-Assistenten zu öffnen. Alternativ kannst du global mit `npm install -g @priaansh-gupta/beast-search` installieren, mit `cargo install bs-cli` (Rust 1.98+) kompilieren, ein statisches Archiv von GitHub Releases laden oder `ghcr.io/priaansh-gupta/beast-search:latest` ausführen. Siehe [INSTALLATION.md](../../INSTALLATION.md).

### Benötigt `bs` zur Laufzeit Python, Node.js, Deno, Docker oder Chromium?

Nein. Die kompilierte `bs`-Binärdatei ist eigenständig und läuft ohne Python, Node.js, Deno, Docker oder Headless Chromium. Sie nutzt BoringSSL-TLS-Imitation und eine isolierte Offline-QuickJS-NG-Sandbox statt einer Browser-Flotte.

### Wie groß ist das `bs`-Release-Binary und wie schnell ist der Warmstart?

Das gestrippte Fat-LTO-Binary `bs.exe` (`v0.4.0`) ist `27.774 MiB` (`29,123,072` Bytes) groß mit einem Warmstart-Median von `93.57 ms` (`bs --version`, 5 Läufe zwischen `86.45` und `130.43 ms`).

### Welche KI-Coding-IDEs und MCP-Clients konfiguriert `bs install` automatisch?

`bs install` erkennt und konfiguriert installierte Clients wie Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline und Zed. Es werden nur erkannte Clients angezeigt.

### Wie prüfe ich IDE-Konfigurationsänderungen mit `bs install --dry-run`?

Führe `bs install --dry-run` (oder `bs install-mcp --dry-run`) aus, um die exakten MCP-Einträge anzuzeigen, ohne Dateien zu verändern. Anschließend wendet `bs install` die Änderungen an.

### Wie deinstalliere ich `bs`, ohne andere MCP-Server zu verändern?

Führe `bs uninstall` (Alias `bs uninstall-mcp`) aus. Es entfernt gezielt nur den `beast-search`-Eintrag und lässt alle anderen MCP-Server und Kommentare unangetastet.

### Wie starte ich den minimalen Read-Only-GHCR-Container für `bs mcp`?

Führe `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` aus. Für progressive Erkennung aller 45 Tools hänge `--mode discover` an.

### Wie prüfe und installiere ich Updates mit `bs update --check`?

`bs update --check` prüft das neueste GitHub-Release-Tag und die Prüfsummen ohne Änderung am Binary. `bs update` lädt das verifizierte Release herunter und ersetzt die Binärdatei.

---

## 2. Zero-Key-Versprechen & optionales BYOK

### Welche Beast Search-Befehle funktionieren komplett kostenlos ohne API-Keys?

Web-Metasuche, Stealth Fetch, Extraktion, Crawl, Map, 4-stufiges Deep Research, `Shopping & Coupons` (`bs shop`, `bs deals`), Skill-Sicherheitsscans, `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), Entwickler-Doku, Paket-Audits, `Papers, Books & Patents` (legales OA), Datensätze, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258 News-Feeds, `Media, Music & Sound`, `Fonts & Colors`, Design-Specs, `SEO`/`GEO`/`AEO`/`a11y`-Audits und schreibgeschützte lokale Dateianalyse funktionieren ohne API-Keys.

### Wann werden optionale BYOK-Tokens benötigt?

Optionale Bring-Your-Own-Key (BYOK)-Tokens sind für Kern-Suche und Fetch nie erforderlich. Sie werden nur für tiefere authentifizierte Abdeckung auf strengen sozialen Plattformen (X, LinkedIn, Instagram, TikTok, Reddit OAuth) oder kommerzielle Medienanbieter (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab) gebraucht.

### Wie übergebe ich optionale Keys sicher, ohne sie in den Chat zu kopieren?

Nutze host-native maskierte Felder — `mcpb/manifest.json` `user_config`, `.claude-plugin/plugin.json` `userConfig`, `.cursor-plugin/plugin.json` `variables` — oder lokale Umgebungsvariablen. Füge niemals API-Keys, Cookies oder OTPs in einen LLM-Chat ein.

### Was passiert, wenn ein optionaler `${VAR}`-Platzhalter in der MCP-Config nicht gesetzt ist?

Nicht gesetzte `${...}`-Vorlagen werden als abwesend behandelt und ignoriert. Beast Search fällt automatisch in den anonymen/Zero-Key-Modus zurück.

### Macht `bs` Geheimnisse und Cookies in Debug-Logs unkenntlich?

Ja. Alle Token-, API-Key- und Cookie-Werte werden in `Debug`-Ausgaben und strukturierten Logs als `[REDACTED]` maskiert.

### Liest oder automatisiert `bs` jemals mein persönliches Browser-Profil?

Nein. Beast Search liest niemals Browser-Cookie-Speicher oder Benutzerprofile. Session-Cookies sind strikt Opt-in über `--cookie-file` oder Umgebungsvariablen.

### Wie erweitern `sources/`-Overlays und OPML 2.0-Importe die Zero-Key-Feeds?

Beast Search unterstützt **14 ausfallsichere `sources/`-Overlays** für eigene Registries, RSS-Feeds, Jobbörsen und Verzeichnisse ohne Neukompilierung sowie **OPML 2.0**-Import in `bs news`. Siehe [docs/sources.md](../../docs/sources.md).

---

## 3. MCP-Modi, Kontextbudgets & `ErrorEnvelope`

### Was ist der Unterschied zwischen `lean`, `discover`, `full` und `custom`?

- `--mode lean` *(Standard)* stellt `search` und `fetch` mit minimalem Overhead bereit.
- `--mode discover` stellt `search_tools` und `call_tool` als Meta-Router über alle **45** Tools bereit.
- `--mode full` exponiert alle **45** Tools direkt (mit `--compact-schemas` kompakter).
- `--mode custom --tools <liste>` gibt nur die gewünschte Allowlist frei (oder `enabled_tools` aus `config.toml`).

### Wie viele Tools und Zeichen nutzt `discover` im Vergleich zu `full`?

`discover` exponiert `2` Tools mit `1,022` RPC-Zeichen (`941` Tools-JSON, `~235` Tokens) — **`-96.3%`** gegenüber `full` (`43` Tools, `25,680` RPC-Zeichen, `25,599` Tools-JSON, `~6,400` Tokens). `lean` nutzt `2` Tools und `1,033` RPC-Zeichen (`989` Tools-JSON, `~247` Tokens).

### Wie verhindert `discover` Tool-Bloat in Turn 0?

Statt 43 ausführliche JSON-Schemas in jeden Prompt zu injizieren, bewirbt `discover` nur `search_tools` und `call_tool`. Der Agent sucht Tools bei Bedarf und lädt nur das benötigte Schema.

### Wann sollte ich `bs mcp --mode full --compact-schemas` nutzen?

Wenn dein Client keinen Meta-Router nutzen kann und alle 45 Tools sofort sichtbar sein sollen: `12,952` RPC-Zeichen (`~3,218` Tokens, **`-49.7%`** gegenüber `full`).

### Wie aktiviere ich gezielt einzelne MCP-Tools mit `--mode custom`?

Übergebe `--mode custom --tools search,fetch,docs,pkg,research` oder setze `mcp_mode = "custom"` und `enabled_tools = [...]` in `config.toml`.

### Wie betreibe ich `bs mcp` über Streamable HTTP mit Bearer-Auth?

Starte `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. `/mcp` erzwingt ein `1 MiB`-Body-Limit, ein Sliding-Window-Rate-Limit (`120` Anfragen / `60` s pro IP), `Host`/`Origin`-Prüfungen und Bearer-Auth auf Nicht-Loopback-Bindings.

### Was passiert, wenn eine MCP-Antwort das Kontextlimit überschreitet?

Zu große Ausgaben werden gekürzt und lokal gespeichert (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) mit Hinweis `[Truncated — Full output saved: <path>]`.

### Was ist `ErrorEnvelope` und wie beheben Agenten `isError: true`?

Bei Fehlern liefert `bs mcp` `isError: true` samt `structuredContent` als `ErrorEnvelope` (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`) mit den Feldern `code`, `message`, `retryable`, `did_you_mean`, `retry_example` und `hint`.

### Wie sparen `--text-only`, `--max-chars`, `--budget-tokens` und `--wrap-untrusted` Tokens?

Diese globalen Flags kürzen Ausgaben UTF-8- und Codeblock-sicher (`--text-only`, `--max-chars`, `--budget-tokens`) und umschließen externe Inhalte zum Schutz vor Prompt Injection (`--wrap-untrusted`).

---

## 4. Websuche & Bot-geschützter Fetch

### Welche Suchmaschinen kombiniert `bs search` und wie rankt RRF (`k=60`)?

`bs search` fragt parallel DuckDuckGo (samt Lite-Fallback), Bing, Yahoo, Startpage, Mojeek und Wikipedia sowie optional `BS_SEARXNG_URL` ab. Ergebnisse werden dedupliziert, bereinigt, für `site:` strikt gefiltert und per Reciprocal Rank Fusion (`k=60`) zusammengeführt.

### Wie genau ist die Live-Suche in `bs bench --search`?

In `v0.4.0` bestand Beast Search **`29 / 30` (`96.67%`)** Anfragen mit `0.7565 s` Median, `1.3159 s` p95 und `20.57 MiB` RSS. Der einzige Fehlschlag war `arch linux wiki`.

### Kann ich meine eigene SearXNG-Instanz über `BS_SEARXNG_URL` anbinden?

Ja. Setze `BS_SEARXNG_URL=http://127.0.0.1:8888`, um SearXNG in die Metasuche einzubinden.

### Wie handhabt `bs fetch` TLS/HTTP2-Fingerprinting ohne Chromium?

`bs fetch` nutzt BoringSSL-TLS/HTTP2-Client-Personas (`--preset`) direkt aus Rust und spart so Hunderte MiB Speicher pro Tab.

### Welche Bot-Schutz-Anbieter bestehen `bs bench --bots`?

`v0.4.0` bestand **`44 / 61` (`72.13%`)** Seiten (`1.4579 s` Median, `5.1848 s` p95, `41.42 MiB` RSS): Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`.

### Wie löst `bs fetch` Anubis-PoW oder leichte JS-Challenges offline?

`bs-challenge` enthält einen reinen Rust-SHA-256-PoW-Solver (`pow_challenge.rs`) und eine eingebettete Offline-QuickJS-NG-Laufzeit ohne externen Browser.

### Welche Sicherheitsgrenzen gelten für die Offline-QuickJS-NG-Sandbox?

`16 MiB` Heap, `256 KiB` Stack, `5 s` Interrupt-Timeout; kein Zugriff auf Dateisystem, Netzwerk oder Host-Prozesse.

### Wie extrahiert `bs fetch --preset` sauberes Markdown, Text oder `@eN`-Referenzen?

Durch schnelles Rust-HTML-Parsing (`bs_5000`: `1.1084 ms` Ø, `34.0×` schneller als Python), CSS-Selektor-Bereinigung und `@eN`-Elementreferenzen.

### Wie verhindern `bs crawl` (`redb`-Spill) und `bs map` unkontrollierte Crawls?

`bs crawl` begrenzt seine Queue per `redb`, `AutoThrottle` und RFC 9309 `robots.txt`. `bs map` erkennt URLs über `/llms.txt`, `/robots.txt` und XML-Sitemaps.

### Wie erzwingt `bs` SSRF-Schutz, DNS-Pinning und Redirect-Prüfung?

Es blockiert Nicht-HTTP(S)-Schemas, Zugangsdaten, `localhost`, private/Loopback/Link-Local/CGNAT/ULA-IPs, NAT64 und 6to4, pinnt validierte IPs und prüft jeden Redirect (`MAX_REDIRECTS = 5`).

---

## 5. Deep Research & 4-Stufen-Router

### Wie führt `bs research` 4-stufiges Deep Research ohne LLM-API durch?

Deterministisch in Rust: (1) Intent-Klassifikation & Planung, (2) parallele Suche & Fetch, (3) Deduplizierung, Ranking & 2-Hop-Expansion, (4) Synthese mit Inline-Quellen `[1]..[N]`.

### Was sind `ResearchIntent`, `FreshnessWindow` (`24h..5y`) und `score_with_confidence`?

`ResearchIntent` klassifiziert den Anfragetyp, `FreshnessWindow` wendet Zeitabklingung (`24h` bis `5y`) an, und `score_with_confidence` kombiniert RRF (`k=60`), Bestätigung über mehrere Domains, BM25F + `q-log` und Domain-Autorität.

### Was meldet `FallbackMeta` und wie werden Konflikte/Duplikate behandelt?

`FallbackMeta` dokumentiert transparente Fallbacks bei dünner Beleglage. MinHash entfernt Duplikate, MMR sichert Vielfalt, und widersprüchliche Aussagen werden nebeneinander ausgegeben.

### Wie begrenze ich die Ausgabe mit `--depth` und `--budget-tokens`?

Nutze `--depth <N>` für die Hop-Tiefe und `--budget-tokens <N>` für das Token-Budget. Für parallele Rohsuchen nutze `bs search-batch`, für bis zu `32` abhängige DAG-Schritte `bs batch`.

---

## 6. Optionale lokale KI-Sidecars (`Vision, OCR & Embeddings`)

### Sind Vision-, OCR-, Embeddings- oder STT-Modelle im `bs`-Binary enthalten?

Nein. `bs` enthält **keine gebündelten Modellgewichte**. `local_ai.tier` steht standardmäßig auf `off`. Pfade wie `extract_model_path`, `vision_model_path` und der Fallback `ocr_mobile` bleiben lokal und inaktiv, bis sie explizit aktiviert werden.

### Welche 7 Sprachen unterstützt das optionale `compact_stt`?

`en`, `es`, `fr`, `de`, `it`, `pt` und `nl` (CPU-only, standardmäßig aus, keine C-FFI-Bindungen im Kern-Binary). Alle Kern-Workflows und alle 45 MCP-Tools funktionieren zu 100 % ohne Sidecars.

---

## 7. Skill-Sicherheit & Supply-Chain-Pinning

### Welche Bedrohungen erkennt `bs skill-search` statisch ohne Code-Ausführung?

Prompt Injection (`PI-001..003`), Unicode-Smuggling (`UNI-001..004`), Secret-Exfiltration (`EXFIL-001..003`), gefährliche Shell-/Eval-Aufrufe (`EXEC-001..005`), MCP-Tool-Poisoning (`MCP-001..004`), Typosquatting und SPDX-Lizenzprobleme (`SUP-001..003`) — jeweils mit `0..=100` Risikoscore (`Safe`/`Caution`/`DoNotInstall`) und `file:line`-Nachweis.

### Wie schütze ich mich mit `--pin` und `--verify-pin` vor Rug Pulls?

Erstelle mit `bs skill-search <target> --pin skill.pin.json` einen SHA-256-Schnappschuss und prüfe später mit `--verify-pin skill.pin.json` auf Änderungen. Zip-Archive sind auf `16 MiB` begrenzt und blockieren Path-Traversal. Siehe [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. Jobs & Karriere-Intelligence

### Wie fragt `bs jobs` 533 Arbeitgeber über 10 ATS-APIs ohne Keys ab?

`bs jobs` nutzt öffentliche JSON-Endpunkte von 533 Arbeitgebern (u. a. Greenhouse, Lever, Ashby) sowie 8 Live-Remote-Feeds, 109 regionale Jobbörsen und die anonyme LinkedIn Guest Jobs-Suche (ohne Cookies). Es unterstützt CV-Matching, Snapshot-Deltas, Authentizitätsscores und eigene `sources/`-Overlays. Siehe [docs/jobs.md](../../docs/jobs.md).

---

## 9. `Identity Lookup` (`bs hunter` / `bs osint`) & Domain-Recon

### Was enthält `bs hunter` (`bs osint`) im Vergleich zu Sherlock, Maigret und Findomain?

**480 Handle-Signaturen**, **60 Wappalyzer-kompatible Tech-Fingerprints**, passive Certificate-Transparency-(CT)-Subdomains, Soft-404-Filterung, Favicon-Hashing, IANA-RDAP-Abfragen und TweetFeed v1 IOC-Anreicherung in einem passiven, SSRF-geschützten Binary mit `--json`-Ausgabe. Siehe [docs/hunter.md](../../docs/hunter.md).

---

## 10. `Universities & Scholarships`, `Travel, Visas & Maps` & `Papers, Books & Patents`

### Was bieten `bs academia`, `bs visas`, `bs papers`, `bs books` und `bs maps`?

- `bs academia`: `uni` (`--compare`), `scholarships` (`.ics`-Export), `tests`, `exchanges`, `visa` (**10 offizielle Studentenvisaportale**). Siehe [docs/academia.md](../../docs/academia.md).
- `bs visas --country <ISO2>`: **15 offizielle Regierungsportale** für **8 Visa-Typen** mit Anti-Spoofing-Domain-Wächter. Siehe [docs/visas.md](../../docs/visas.md).
- `bs papers`: arXiv, OpenAlex, Semantic Scholar, Europe PMC (legales OA `--extract`/`--download`).
- `bs books`: Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex, Google Books (`free-ebooks`). Siehe [docs/books.md](../../docs/books.md) und [docs/patents.md](../../docs/patents.md).
- `bs maps`: OpenStreetMap Nominatim und Overpass ohne Keys. Siehe [docs/maps.md](../../docs/maps.md).

---

## 11. `Startups, Investors & Grants`, Sponsoren, `bs shop` & `bs deals`

### Was leisten `bs startups`, `bs investors`, `bs sponsors`, `bs free`, `bs shop` und `bs deals`?

- `bs startups --mode`: `launches`, `funding`, `funded`, `launch`, `sponsors`, `investors` (inkl. `curated launch directory catalog`, `CC BY 4.0`). Siehe [docs/startups.md](../../docs/startups.md).
- `bs investors`: Öffentliche SEC EDGAR `Form D`/`Form C` & `Form ADV`-Links mit `110 ms` Rate-Cap plus offene Verzeichnisse (OpenVC, Colaeb, FindFunding.vc, FishTank, NFX Signal). Siehe [docs/investors.md](../../docs/investors.md).
- `bs sponsors`: OpenCollective GraphQL v2, GitHub Sponsors, JSON-LD, ProPublica 990. Siehe [docs/sponsors.md](../../docs/sponsors.md).
- `bs free`: Kuratierte Free Tiers und Credits (inkl. `curated startup credits catalog`, `CC BY 4.0`) mit `--stack` und `--compare`. Siehe [docs/free.md](../../docs/free.md).
- `bs shop`: Produkte, Barcodes, Frankfurter-FX (`24h` TTL), Flug-/Zug-Vergleichslinks und reine Rust-Festkomma-`Money`-Arithmetik. Siehe [docs/shop.md](../../docs/shop.md).
- `bs deals`: CheapShark, OzBargain/DealNews RSS und direkte `/deals`-Seiten; blockiert SEO-Coupon-Farmen (`BLOCKED_COUPON_FARM_DOMAINS`). Siehe [docs/deals.md](../../docs/deals.md).

---

## 12. News, `Media, Music & Sound` & `Events & Communities`

### Welche Quellen nutzen `bs news`, `bs media`, `bs music`, `bs communities`, `bs doomscroll`, `bs intent`, `bs youtube` und `bs reddit`?

- `bs news`: **258** verifizierte RSS/Atom-Feeds aus **32 Ländern**, OPML 2.0-Import und Forex Factory-Wirtschaftskalender. Siehe [docs/news.md](../../docs/news.md).
- `bs media`: Wikimedia Commons, Openverse, NASA, Internet Archive, Met CC0, Art Institute of Chicago IIIF, Iconify (200k+ SVGs) und Poly Haven CC0.
- `bs music`: MusicBrainz, Cover Art Archive, ListenBrainz, LRCLIB, Radio Browser, Wikidata, Openverse Audio; `--kind sfx` warnt bei nicht-kommerziellen Lizenzen wie BBC RemArc. Siehe [docs/music.md](../../docs/music.md).
- `bs communities`: Öffentliche Communities ohne Umgehung von Turnstile-Gates. Siehe [docs/communities.md](../../docs/communities.md).
- `bs doomscroll` / `bs intent`: Trends, Problemfelder und `DemandSummary`.
- `bs youtube --list-tracks`: Mehrsprachige Untertitel ohne Videodownload.
- `bs reddit`: Öffentliche Archive (PullPush, Arctic Shift) mit optionalem OAuth bei Rate-Limits.

---

## 13. Soziale Plattformen & BYOK-Datenschutz

### Welche sozialen Befehle laufen öffentlich ohne Login?

`bs x`, `bs linkedin`, `bs insta`, `bs facebook` und `bs tiktok` nutzen öffentliche Endpunkte und domain-validierte `site:`-Suchen (`x.com`, `linkedin.com`, `instagram.com`, `facebook.com`, `tiktok.com`). Bei Login-Walls liefert `bs` transparente Warnungen statt Blockaden zu umgehen. TikTok wird in Indien als ISP-gesperrt erkannt. `bs x` nutzt FxTwitter- und Syndication-Fallbacks. Siehe [docs/x.md](../../docs/x.md).

---

## 14. `Git Intelligence`, Doku, Pakete, Design, `Fonts & Colors` & Audit

- `bs git --arch`: 4-schichtige Personalized-PageRank-Karte (`alpha=0.85`, `25` Iterationen). `bs git --advise`: ADR, Kapazitätsplanung und Mermaid-Flowchart. Unterstützt GitHub, GitLab, Codeberg/Gitea und lokale Repos. Siehe [docs/git.md](../../docs/git.md).
- `bs docs`: `--llms`, `--diff <pkg>@<v1>..<v2>`, `--stackoverflow`, `docs.rs`, MDN, PyPI, npm, Go, RFC und OpenAPI. Siehe [docs/docs.md](../../docs/docs.md).
- `bs pkg`: **12 Registries**, **9 Manifest/Lockfile-Familien**, OSV-Advisories, `--upgrade-plan`, SPDX und SBOM. Siehe [docs/pkg.md](../../docs/pkg.md).
- `bs design`: `--lint`, `--export dtcg|css|tailwind`, `--patterns`, `--breakpoints`. Siehe [docs/design.md](../../docs/design.md).
- `bs ui`: **156 UI-Bibliotheken** (`782` Einträge), **50 Themes**, **23 CRO-Frameworks**. Siehe [docs/ui.md](../../docs/ui.md).
- `bs fonts`: **113 kuratierte** + **`1,700+`** Fontsource-Schriften, `--scale`, `--hygiene`. Siehe [docs/fonts.md](../../docs/fonts.md).
- `bs colors`: `--from-image` (PNG mit `32 MiB`-Inflate-Schutz), `--combos` (WCAG/APCA), `--shadcn`. Siehe [docs/colors.md](../../docs/colors.md).
- `bs audit`: 125+ SEO/GEO/AEO-Regeln, `redb`-PageRank, `--keywords` (4 Signale), `--a11y`. Siehe [docs/audit.md](../../docs/audit.md).

---

## 15. Lokale Dateianalyse & KI-Sitzungssuche

### Ist `bs local` (`bs find`) strikt schreibgeschützt und Fail-Closed?

Ja. Standardmäßig ist `features.local.enabled = false` und `allow_local_roots` leer. Sensitive Pfade (`.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`, `.env*`, Schlüssel, Zertifikate) sind bedingungslos blockiert. Unterstützt `--props` (SHA-256 bis `64 MiB` + MIME-Spoof-Check), `--list-archive`, `--duplicates`, `--all-drives`, `--scan` und `--sessions` (9 KI-Coding-Tools, gedeckelt bei `20,000` Dateien, Tiefe `12`, `8 MiB` pro Datei). Siehe [docs/local.md](../../docs/local.md).

---

## 16. Lizenz, SDKs & Fehlerbehebung

### Welche Lizenz nutzt Beast Search und welche SDKs gibt es?

Beast Search `v0.4.0` steht unter **`AGPL-3.0-only`** ([LICENSE](../../LICENSE)). Eine **kommerzielle Dual-Lizenz** ist verfügbar (siehe [CLA.md](../../CLA.md)). `CC BY 4.0`-Quellen stehen in [NOTICE](../../NOTICE). SDKs: Rust (`crates/bs-sdk`), Python (`sdk/python/`), TypeScript (`sdk/ts/`), Go (`sdk/go/`). Alle **15** Workspace-Crates nutzen `#![forbid(unsafe_code)]` (`0` `unsafe {`-Blöcke, `0` CVEs).

### Wie behebe ich `cooldown (CAPTCHA)`, `HTTP 429`, `auth_required` oder bot-geschützte Seiten?

Bei `HTTP 429` weicht `bs` automatisch auf gesunde Engines aus. Bei `auth_required` nutze Zero-Key-Quellen oder optionale BYOK-Tokens. Strenge Bot-Schutzsysteme (Imperva `0/2`, Fastly `0/1`) werden nicht umgangen; nutze ggf. `--cdp-url` oder offizielle APIs. Diagnose mit `bs config show` und `bs bench --smoke`.

---

## 17. Vergleich (Sachliche Open-Source-Übersicht)

- **Firecrawl:** Cloud-API/Docker mit Credit-Abrechnung vs. lokales `27.774 MiB` Rust-Binary (`AGPL-3.0-only`) ohne Keys.
- **Tavily / Exa / Perplexity:** Gehostete APIs/LLMs vs. lokale Zero-Key-Metasuche (`k=60`) und 4-stufiger Rust-Research-Router mit Inline-Quellen `[1]..[N]`.
- **Crawl4AI / Playwright:** Python/Node + Chromium vs. BoringSSL-TLS und Offline-QuickJS-NG (`41.42 MiB` RSS).
- **SearXNG:** Docker/Python-Server vs. statisches Binary mit optionalem `BS_SEARXNG_URL`.
- **Sherlock / Maigret / Findomain:** Getrennte Tools vs. gebündeltes `bs hunter` (`480` Handles, `60` Tech-Fingerprints, CT, RDAP, IOC).
- **DataForSEO / Ahrefs:** Bezahlte Backlink-Datenbanken vs. kostenloses 4-Signal-`bs audit --keywords`.
- **Snyk Agent Scan / SkillSpector:** Externe Scanner vs. eingebautes `bs skill-search` mit `0..=100` Risikoscore und SHA-256 `--pin`/`--verify-pin`.
