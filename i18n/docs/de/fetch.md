# Beast Search `fetch`: Unauffälliger Webseiten-Abruf als Markdown

`bs fetch` lädt eine Webseite mit Browser-ähnlicher TLS-Imitation herunter, löst bei Bedarf Bot-Challenges offline mit QuickJS und konvertiert HTML in sauberes Markdown, Klartext oder Roh-HTML. Alles läuft lokal in einer einzigen Binärdatei ohne Headless-Chromium-Installation.

## Teil 1 — Produktüberblick

Eine moderne Webseite per einfachem Skript zu lesen, scheitert ständig. Websites zeigen Bot-Prüfseiten, verstecken Artikel hinter Navigationsballast oder zwingen Sie dazu, einen schweren Browser zu starten, nur um ein paar Absätze Dokumentation zu lesen.

Beast Search holt sauberes, gut lesbares Markdown direkt aus Dokumentationen, Blogs und öffentlichen Foren — handelt schlanke Formate automatisch aus, entfernt Navigationsrauschen und löst gängige Seitenprüfungen zügig, ohne einen Desktop-Browser zu starten oder Cloud-Gebühren pro Seite zu berechnen.

Für wen es gedacht ist:

- **Autoren & Researcher**, die überladene Webartikel in Sekunden in saubere, lesbare Notizen verwandeln.
- **Ingenieure**, die aktuelle Dokumentation und Referenzen ohne den Ballast langsamer Browser-Automatisierung abrufen.
- **KI-Assistenten**, die Webseiten kompakt lesen und dabei Platz im Kontextfenster sparen.

---

## Teil 2 — Technische Referenz

### Architekturdiagramm

```mermaid
flowchart LR
    URL["Ziel-URL (http / https)"] --> SSRF["SSRF-Schutz (bs-core)"]
    SSRF --> TLS["Stealth-TLS-Fetch (safari/chrome/firefox/edge)"]
    TLS --> CHK{"Bot-Challenge?"}
    CHK -- "Ja" --> QJS["Offline-QuickJS-Solver (bs-challenge)"]
    CHK -- "Nein" --> EXT["bs-extract (HTML nach md/text/html)"]
    QJS --> EXT
    EXT --> AI{"Optionales local_ai-Sidecar?"}
    AI -- "Aus (Standard) / nicht vorhanden" --> CACHE["PageCache (16 Seiten, 4 MiB, 5m TTL)"]
    AI -- "Konfiguriert" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> CACHE
    CACHE --> OUT["Aufgeteilte Ausgabe (40,000 Zeichen/Chunk)"]
```

### CLI-Syntax & Flags

```bash
bs fetch <URL> [--format <md|text|html>] [-s|--css <SELECTOR>] \
  [--impersonate <safari|chrome|firefox|edge|random|none>] \
  [--no-fallbacks] [--no-challenges] [--timeout <MS>] \
  [--raw] [--outline] [--no-links] [--json]
```

| Flag | Standard | Beschreibung |
| --- | --- | --- |
| `<URL>` | erforderlich | Ziel-URL (`http://` oder `https://`). |
| `--format <FMT>` | `md` | Ausgabeformat (`md`, `markdown`, `text` oder `html`). |
| `-s`, `--css <SEL>` | keiner | Optionaler CSS-Selektor zum Extrahieren passender Elemente. |
| `--impersonate <PROF>` | `safari` | Browser-TLS-Imitationsprofil (`safari`, `chrome`, `firefox`, `edge`, `random`, `none`). |
| `--no-fallbacks` | `false` | Deaktiviert Fallback-User-Agents für Link-Vorschauen bei Blockierung. |
| `--no-challenges` | `false` | Deaktiviert das Offline-Lösen von Bot-Challenges via QuickJS. |
| `--timeout <MS>` | `30000` | Gesamtes Timeout in Millisekunden. |
| `--raw` | `false` | Deaktiviert Markdown-Aushandlung und Inhaltsbereinigung. |
| `--outline` | `false` | Stellt eine H1–H3-Gliederung mit Zeichen-Offsets voran. |
| `--no-links` | `false` | Entfernt Linkziele, behält aber den Ankertext. |
| `--json` | `false` | Strukturiertes JSON statt formatiertem Text ausgeben. |

### Eingabeformen

- Vollständige HTTP/HTTPS-URLs: `bs fetch https://example.com/docs`
- Gezielte Extraktion mit CSS: `bs fetch https://example.com -s "article main"`
- Navigation in langen Seiten per MCP: Übergeben Sie den `offset` vom Ende des vorherigen Blocks, um die nächsten `40,000` Zeichen ohne erneuten Download aus dem Cache zu lesen.

### MCP-Tool & JSON-Beispiel

`fetch` ist in den MCP-Modi `lean`, `discover`, `full` und `custom` verfügbar. Im Modus `lean` werden nur `url` und `offset` offengelegt, sofern nicht `--extended-params` gesetzt ist (was `format` und `css_selector` ergänzt). In `full` und `custom` stehen zusätzlich `raw`, `outline`, `no_links` und `max_chars` bereit.

```json
{
  "name": "fetch",
  "arguments": {
    "url": "https://example.com/guide",
    "offset": 0,
    "format": "markdown",
    "outline": true
  }
}
```

Beispielausgabe:

```markdown
# Example Guide
Source: https://example.com/guide

## Outline
- H1 Example Guide (offset 0)
- H2 Installation (offset 142)

## Installation
Install the single binary and run `bs --help`.
```

### `config.toml`-Schalter

```toml
[features.fetch]
enabled = true            # Enable bs fetch
extract = true            # Enable bs extract
map = true                # Enable bs map
crawl = true              # Enable bs crawl
offline_challenges = true # Enable offline QuickJS challenge solving
```

### Caching, Rate-Limits & selbstheilende Fehler

- MCP-`fetch` speichert extrahierte Seiten in einem bytebegrenzten In-Memory-LRU-Cache (`KEPT_PAGES = 16`, `MAX_CACHE_BYTES = 4 MiB`, `PAGE_TTL = 5 minutes`).
- Cache-Schlüssel enthalten `url`, `format`, `outline`, `prune`, `no_links` und `max_chars`. Anfragen mit `css_selector` umgehen den Cache.
- Antworten werden in Blöcken von bis zu `40,000` Zeichen (`PAGE_CHARACTERS = 40_000`) mit einem `offset`-Zeiger zur Fortsetzung zurückgegeben.
- Die parallele Ausführung von MCP-Tools ist auf 4 gleichzeitige Aufrufe begrenzt (`WORK_CONCURRENCY = 4`).

Beispiel für eine selbstheilende Fehlerhülle (`--json`):

```json
{
  "error": "unsupported --impersonate 'opera'",
  "why": "The requested TLS impersonation profile is not recognized.",
  "suggestion": "Choose one of: safari, chrome, firefox, edge, random, none.",
  "example": "bs fetch https://example.com --impersonate chrome"
}
```

### Optionale lokale KI-Sidecar-Hooks (`Vision, OCR & Embeddings`)

`bs-core` enthält reine Rust-Sidecar-Hooks ohne C-FFI (`local_ai`) für optionale Workflows mit **Vision, OCR & Embeddings**:

- **`compact_extract`** — gestuftes Layer-Slicing (`low`: 2–4 Schichten, `medium`: 10–16 Schichten, `high`: 20 Schichten) für Extraktion, Dense Embeddings und Routing.
- **`ocr_mobile`** — mobiles ONNX-OCR-Paket (oder schnelles/kleines OCR bei `low`).
- **`vision_model`** — Vision-OCR und Szenenbeschreibung (aktiv bei `high`).

Lokale KI steht standardmäßig auf `tier = "off"` — mit **null mitgelieferten Modellgewichten**, **null automatischen Downloads** und **null C-FFI**. Ist sie deaktiviert oder fehlt ein konfiguriertes Sidecar-Binary, liefert Beast Search `LocalAiOutcome::Fallback` und arbeitet nahtlos mit der reinen Rust-Pipeline `bs-extract` / `BM25F` weiter. Siehe [Konfiguration](../../../docs/config.md) für Details.

### Ehrliche Grenzen ohne API-Keys

`bs fetch` führt keine vollständigen Single-Page-Web-Apps in einer echten Browser-Engine aus und umgeht keine interaktiven CAPTCHAs oder Paywall-Logins. Wenn eine Website eine vollständige DOM-Laufzeit oder eine angemeldete Sitzung erfordert, übergeben Sie in MCP optional einen externen CDP-Endpoint (`bs mcp --cdp-url ws://...`) oder exportieren Sie Cookies explizit, wo unterstützt.

### Häufige Fragen (FAQ)

**Installiert `bs fetch` Chromium oder Playwright?**
Nein. Es nutzt native Rust-TLS-Imitation und einen eingebetteten Offline-QuickJS-Challenge-Solver.

**Wie lese ich eine sehr lange Webseite per MCP, ohne das Kontextfenster zu sprengen?**
Rufen Sie `fetch` mit `offset: 0` auf. Jede Antwort ist auf 40.000 Zeichen begrenzt und nennt den nächsten `offset` für den 5-Minuten-LRU-Cache.

**Was bewirkt `--raw`?**
Es überspringt die Markdown-Aushandlung und die heuristische Inhaltsbereinigung und gibt die ungekürzte Extraktionsausgabe zurück.

Zurück zum [Dokumentationsindex](../../../docs/README.md).
