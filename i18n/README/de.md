<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — Rust-Websuche ohne API-Keys, Stealth Fetch, Deep Research, Shopping & Gutscheine, Identity Lookup und MCP-Server" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 Anleitungen" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="Lizenz: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**Schluss mit kostenpflichtigen API-Credits und gigabyteweise Headless Chrome, nur um im Web zu suchen.**
**Eine einzige 26.92 MiB große Rust-Binärdatei liefert dir über 32 Such-, Recherche-, Shopping- und Intelligence-Workflows ohne API-Keys — sofort einsatzbereit als KI-Agenten-Plugin, eigenständige CLI und mehrsprachiges SDK.**

Kein Python, Node.js, Deno, Docker oder Chromium erforderlich.

```bash
npx @priaansh-gupta/beast-search   # Sofort starten & interaktives `bs install` ausführen
```

**[Schnellinstallation](#schnellinstallation--ki-agenten-verbinden)** · **[Funktionen](../../FEATURES.md)** · **[Doku (62 Anleitungen)](../../docs/README.md)** · **[Benchmarks](../../BENCHMARKS.md)** · **[FAQ](de.md)** · **[SDKs](#sdks--pakete)** · **[Sicherheit & Lizenz](#sicherheit-datenschutz--lizenz)**

---

## Funktionsmatrix

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search Funktionsmatrix mit 32 Karten (16 links, 16 rechts)" width="100%" />
</p>

| Web, KI, Entwicklung & Design | Ökosysteme, Entdeckung & Alltag |
| :--- | :--- |
| **Websuche** — Saubere, gerankte Ergebnisse aus mehreren Suchmaschinen ganz ohne API-Keys | **Startups, Investoren & Fördermittel** — Neue Launches, Finanzierungsrunden, Investoren-Filings und nicht-verwässernde Grants verfolgen |
| **Stealth Fetch** — Moderne, geschützte Webseiten sauber abrufen ohne aufgeblähten Browser-Speicher | **Events, Anbieter & Sponsoren** — Veranstaltungsorte, lokale Dienstleister, öffentliche Communities und frühere Sponsoren finden |
| **Smart Extract** — Überladene Webseiten, PDFs, Dokumente und Tabellen in klares, lesbares Markdown umwandeln | **Shopping & Gutscheine** — Produkte weltweit vergleichen, währungsumgerechnete Preise prüfen und ehrliche Angebote finden |
| **Site Crawl & Map** — Die gesamte Struktur, Sitemaps und wichtigsten Seiten einer Website in Sekunden erfassen | **APIs & Free Tiers** — Kuratierte öffentliche APIs durchstöbern und einen kostenlosen Starter-Stack für jedes Projekt zusammenstellen |
| **Deep Research** — Strukturierte Briefings mit Quellenangaben aus bestätigten und aktuellen Ergebnissen | **Anpassbarkeit** — Eigene Feeds, Verzeichnisse und Präferenzen ergänzen, ohne Standardquellen zu gefährden |
| **Batch-Workflows** — Dutzende Schritte verketten, sodass mehrteilige Recherchen in einem Durchlauf laufen | **Jobs** — Verifizierte Arbeitgeber, Live-Feeds und regionale Jobbörsen mit smartem Rollen-Matching durchsuchen |
| **Vision, OCR & Embeddings**\* — Optionale lokale Erweiterungen, die Bilder auslesen und KI-Tokens sparen | **Identity Lookup** — Öffentliche Benutzernamen, Domains, Tech-Stacks und Online-Fußabdrücke in einem Durchgang prüfen |
| **Skill-Suche** — Agenten-Skills entdecken und vor der Installation statisch auf Risiken scannen | **Universitäten & Stipendien** — Hochschulen, Stipendien, Aufnahmeprüfungen und Austauschprogramme weltweit vergleichen |
| **Live-Doku** — Aktuelle Framework-, Bibliotheks- und Sprachdokumentation statt veralteter Annahmen | **Paper, Bücher & Patente** — Legale Open-Access-Paper, gemeinfreie Bücher und globale Patente durchsuchen |
| **Offene Datensätze** — Saubere öffentliche Datensätze für Forschung, Analytics und Machine Learning finden | **News & Trends** — Globale und lokale Nachrichten, Wirtschaftskalender und aufstrebende Community-Themen verfolgen |
| **Pakete & Sicherheit** — Abhängigkeiten prüfen, bekannte Schwachstellen erkennen und sichere Upgrades planen | **Medien, Musik & Sound** — Kostenlose Bilder, Videos, Icons, Tracks, Songtexte, Radio und Soundeffekte finden |
| **Git Intelligence** — Unbekannte Repositories schnell mit Architekturkarten und Änderungsanalysen verstehen | **Reddit & Discord** — Echte Diskussionen, Problemfelder und aktive öffentliche Server aufdecken |
| **SEO, GEO & AEO** — Ranking-Lücken, KI-Bereitschaft, Keywords und Barrierefreiheits-Mängel finden | **X & Threads** — Öffentliche Unterhaltungen, Updates und Diskussionen auf Mikroblogs verfolgen |
| **Design-Systeme** — Farben, Abstände und Tokens aus Live-Seiten in sofort nutzbare Spezifikationen extrahieren | **YouTube, IG & Facebook** — Videos, Untertitel, Transkripte und öffentliche Creator-Profile durchsuchen |
| **UI & Themes** — Aus kuratierten Komponentenbibliotheken, Theme-Presets und Conversion-Mustern wählen | **Reisen, Visa & Karten** — Offizielle staatliche Visaportale und detaillierte lokale Orte erkunden |
| **Fonts & Farben** — Offene Schriften entdecken, flüssige Typografie-Skalen erstellen und barrierefreie Paletten prüfen | **Dateisuche** — Lokale Dateien sicher auf Duplikate, Metadaten, Bedrohungen und frühere KI-Chats prüfen |

*\*Optionale **Vision, OCR & Embeddings**-Hooks sind standardmäßig deaktiviert, enthalten keine gebündelten Modellgewichte und fallen sauber zurück, wenn sie nicht konfiguriert sind.*

---

## Benchmarks

Alle nachfolgenden Werte stammen aus dem verifizierten **`v0.3.0`**-Release-Build. Vollständige 61-Seiten-Aufschlüsselung und reproduzierbare Befehle: [`BENCHMARKS.md`](../../BENCHMARKS.md).

| Metrik | Verifiziertes `v0.3.0`-Ergebnis | Details |
| :--- | :--- | :--- |
| **Binärgröße** | **`26.916 MiB`** (`28,223,488` B) | Gestrippte Einzeldatei (`bs 0.2.0`) |
| **Warmstart** | **`61.28 ms`** Median | 3 Warmstarts (`59.64`–`90.36 ms`) |
| **Live-Suche (30 Anfragen)** | **`29 / 30` (`96.67%`)** | `0.7565 s` Median, `1.3159 s` p95, `20.57 MiB` RSS |
| **Bot-geschützter Fetch (61 Seiten)** | **`44 / 61` (`72.13%`)** | `1.4579 s` Median, `5.1848 s` p95, `41.42 MiB` RSS |
| **HTML-Parsing (`bs_5000`)** | **`1.0099 ms`** Ø | **`37.3×`** schneller als `37.70 ms` Python-Baseline |
| **MCP `discover` (2 Tools)** | **`1,022` RPC-Zeichen** | `~235` Tokens (**`-96.5%`** vs. vollständiger Katalog) |
| **MCP `lean` (2 Tools)** | **`1,033` RPC-Zeichen** | `~247` Tokens (Standard-Leichtgewicht-Modus) |
| **MCP `full --compact-schemas` (43)** | **`13,598` Tools-JSON-Zeichen** | `~3,400` Tokens (`-49.6%` vs. vollständiger Katalog) |
| **MCP `full` (43 Tools)** | **`26,993` Tools-JSON-Zeichen** | `~6,748` Tokens (Baseline) |
| **Tests & Sicherheit** | **`710` bestanden / `0` fehlgeschlagen / `0` ignoriert** | `0` `unsafe`-Blöcke, `0` bekannte CVEs |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.3.0 Benchmark-Vergleich" width="100%" />
  </picture>
</p>

### Vergleich

Sachliche Einordnung gegenüber gängigen Open-Source- und gehosteten Workflows:

| Ansatz | Beast Search (`bs`) | Alternativer Workflow |
| :--- | :--- | :--- |
| **URL-zu-Markdown & Crawling** | Einzelne lokale Rust-Binärdatei, keine Credit-Gebühren, kein Docker nötig | Gehostete APIs (z. B. Firecrawl) tauschen lokale Ausführung gegen verwaltete Cloud-Warteschlangen |
| **Agenten-Suche & Recherche mit Quellen** | Multi-Engine-Suche ohne Keys und 4-stufige Recherche-Briefings mit Belegen | API-basierte Suchtools (z. B. Tavily, Exa, Perplexity) bieten verwaltete Indizes und LLM-Synthese |
| **Abruf geschützter Seiten** | Leichtgewichtige TLS-Imitation und isoliertes JS (`41.42 MiB` Peak RSS) | Headless-Browser (z. B. Crawl4AI, Playwright) starten komplettes Chromium für schwere Client-Apps |
| **Selbstgehostete Metasuche** | Eingebaute Engines in einer Binärdatei plus optionale eigene SearXNG-Instanz | Gehostetes SearXNG bietet eine Mehrbenutzer-Weboberfläche und Python-Server via Docker |
| **Identity Lookup** | Handles, Domains, Tech-Stacks, RDAP, CT und IOC-Prüfungen in einem Befehl | Spezialtools (z. B. Sherlock, Maigret, Findomain) konzentrieren sich auf einzelne Recon-Aufgaben |
| **SEO-, GEO- & AEO-Audits** | Öffentliche Keyword-Erkennung, Seiten-Audits und Barrierefreiheitsprüfungen | Kommerzielle Suiten (z. B. DataForSEO, Ahrefs) ergänzen proprietäre Klickstrom- und Backlink-Graphen |
| **Sicherheit für Agenten-Skills** | Statisches Scannen und Manipulationsschutz-Pinning vor der Installation | Enterprise-Scanner (z. B. Snyk Agent Scan, SkillSpector) bieten zentrale Policy-Dashboards |

---

## Schnellinstallation & KI-Agenten verbinden

### 1. CLI installieren

```bash
# Sofort per npx starten (Node.js >= 18) oder global installieren
npm install -g @priaansh-gupta/beast-search
bs install

# Oder über crates.io installieren (Rust 1.98+)
cargo install bs-cli
bs install

# Oder den minimalen Read-Only-Container ausführen
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. KI-Coding-IDE verbinden

Führe `bs install` (oder `bs install --dry-run`) aus, um erkannte Clients zu konfigurieren, ohne andere MCP-Server anzutasten. Entfernen jederzeit mit `bs uninstall`.

| IDE / Agent | Einrichtung |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` dann `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (interaktive Mehrfachauswahl-TUI) |

### 3. MCP-Modus wählen

```bash
bs mcp --mode lean                         # Standard: search + fetch (2 Tools)
bs mcp --mode discover                     # Meta-Router über alle 43 Tools (2 Tools, -96.5% Zeichen)
bs mcp --mode full --compact-schemas       # Alle 43 Tools komprimiert (-49.6% Zeichen)
bs mcp --mode full                         # Vollständiger Katalog mit 43 Tools
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

Jeder Fehler liefert einen strukturierten Selbstheilungs-Umschlag (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`), damit sowohl Menschen als auch KI-Agenten beim nächsten Versuch sauber weiterarbeiten können.

---

## Architektur

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14-Crate-Rust-Workspace-Architektur" width="100%" />
</p>

---

## Funktionskatalog & Dokumentation

Jede Funktion bietet eine eigene **Marketing-Übersicht**, **technische Referenz**, **Mermaid-Architekturdiagramm** und fertige CLI/MCP-Beispiele in **[`docs/README.md`](../../docs/README.md)** (`62` Anleitungen):

| Kategorie | Anleitungen | Zentrale Workflows |
| :--- | :---: | :--- |
| **Web, Recherche & Konfiguration** | `12` | Websuche, Stealth Fetch, Markdown-Extraktion, Site Crawl & Map, Batch-DAGs, Workflow-Rezepte (`recipes/*.json`), Deep Research, eigene Overlays, SDKs |
| **Entwicklung, Sicherheit & Design** | `11` | Live-Doku, Git-Architektur, Paket-Audits, Skill-Sicherheit, Identity Lookup, SEO/GEO/AEO-Audits, Design-Systeme, UI, Fonts, Farben, APIs & Free Tiers |
| **Daten, Handel & Entdeckung** | `30` | Shopping & Gutscheine, öffentliche Prospects (`prospects`), Rechtssuche (`legal`), Rückrufe & Lebensmittelsicherheit (`safety`), Event-Rechner (`events-calc`), Jobs, Startups, Investoren, Grants, Sponsoren, Universitäten & Stipendien, Reisen & Visa, Paper, Bücher, Patente, Datensätze, News, Communities, Musik & SFX, Medien, Karten und soziale Plattformen |
| **Lokale Dateien, MCP & Betrieb** | `9` | Schreibgeschützte Datei-Analyse, Preis-/Seitenänderungs-Watch (`watch`), KI-Sitzungsverlauf, MCP-Server-Modi, Agenten-Skills, Installer, Benchmarks, Self-Update, interaktive Shell |

---

## SDKs & Pakete

Bette Beast Search direkt in deine eigenen Apps, Agenten oder CI-Pipelines ein — dieselbe Binärdatei, typisierte Clients, kein Vendor-Lock-in:

| Ökosystem | Paket | Ideal für |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"` ([Anleitung](../../docs/sdk.md)) | Native typisierte Builder, Hooks, SSRF-sichere Webhooks oder direktes Einbetten der Crates |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | KI-Pipelines, Daten-Workflows und optionale lokale Sidecar-Konfiguration |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Node.js-Dienste, Web-Apps und Agenten-Toolchains (ESM & CJS) |
| **Go** | [`sdk/go/`](../../sdk/go/) | Schlanke Backend-Dienste, die die lokale `bs`-CLI umschließen |
| **npm CLI** | `@priaansh-gupta/beast-search` | Sofortige Installation mit automatischer SHA-256-Prüfung (keine Rust-Toolchain nötig) |

---

## Sicherheit, Datenschutz & Lizenz

- **Speicher- & Abhängigkeitssicherheit:** `#![forbid(unsafe_code)]` in allen 14 Workspace-Crates und `bs-cli/src/main.rs` (`0` `unsafe {`-Blöcke); `cargo-audit` meldet **`0` CVEs** (siehe [`SECURITY.md`](../../SECURITY.md) für den Hinweis zu transitiven unmaintained-Warnungen).
- **SSRF- & DNS-Pinning:** Lehnt Nicht-HTTP(S)-Schemas, Zugangsdaten, `localhost`, private/Loopback/Link-Local/CGNAT/ULA-IPv4 & IPv6, NAT64 und 6to4 ab; pinnt validierte IPs und prüft jede Weiterleitung erneut (`MAX_REDIRECTS = 5`).
- **Offline-QuickJS-NG-Sandbox:** `16 MiB` Heap, `256 KiB` Stack, `5s` Interrupt; kein Zugriff auf Dateisystem, Netzwerk, Prozesse oder Umgebungsvariablen.
- **Anti-Spoofing-Wächter für offizielle Visa:** `bs visas` beschränkt Portale auf verifizierte offizielle Regierungsdomains und vermeidet hartcodierte veraltete Gebühren.
- **Schreibgeschütztes `bs local`:** Im MCP standardmäßig Fail-Closed, sofern `allow_local_roots` nicht explizit konfiguriert ist; blockiert `.git`, `.ssh`, `.env*` und Zugangsdatendateien.
- **Optionales Social-Only-BYOK:** Geheimnisse werden in `Debug`-Logs unkenntlich gemacht, nicht gesetzte `${...}`-Vorlagen fallen in den anonymen Modus zurück, und persönliche Browser-Profile werden niemals gelesen oder automatisiert.
- **Lizenz:** Veröffentlicht unter **[`AGPL-3.0-only`](../../LICENSE)**. Eine **kommerzielle Dual-Lizenz** ist für Organisationen verfügbar, die `AGPL-3.0-only` nicht einsetzen können (siehe [`CLA.md`](../../CLA.md)). `CC BY 4.0`-Quellenangaben für Daten Dritter stehen in [`NOTICE`](../../NOTICE).

---

[Mitwirken](../../CONTRIBUTING.md) · [Verhaltenskodex](../../CODE_OF_CONDUCT.md) · [Sicherheitsrichtlinie](../../SECURITY.md) · [Barrierefreiheit](../../ACCESSIBILITY.md) · [FAQ](de.md) · [Changelog](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLM-Index](../../llms.txt) · [Vollständige LLM-Referenz](../../llms-full.txt)
