# Beast Search `extract`: HTTP-Anfragen und gezielte Datei-Extraktion

`bs extract` sendet eine HTTP-Anfrage (`get`, `post`, `put` oder `delete`) mit benutzerdefinierten Headern, Bodies oder Cookies und speichert den extrahierten Inhalt in einer Datei. Die Dateiendung (`.md`, `.txt`, `.html` oder `.json`) wählt automatisch das Ausgabeformat.

## Teil 1 — Produktüberblick

Automatisierungs-Workflows brauchen oft mehr als das bloße Lesen einer Webseite. Vielleicht müssen Sie eine Anfrage mit Payload senden, Header oder Session-Cookies anhängen, genau einen Bereich der Seite isolieren und das bereinigte Ergebnis direkt auf der Festplatte speichern.

Beast Search vereint flexible Anfrageverarbeitung mit ultraschneller strukturierter Extraktion in einem Werkzeug. Statt anfällige Shell-Skripte mit Ad-hoc-Parsern zu verketten, senden Sie die Anfrage, isolieren exakt den gewünschten Inhalt und schreiben die sauber formatierte Ausgabe direkt in eine Datei.

Für wen es gedacht ist:

- **Automatisierungsingenieure**, die zuverlässig saubere Snapshots erfassen und autorisierte Endpoints testen.
- **Datenanalysten**, die strukturierte Webinhalte ohne fragile Regex-Ketten in saubere Dateien ziehen.
- **CI-Pipelines**, die reproduzierbare Web-Fixtures schnell und ohne zusätzliche Laufzeitabhängigkeiten archivieren.

---

## Teil 2 — Technische Referenz

### Architekturdiagramm

```mermaid
flowchart LR
    REQ["Methode + URL + Header/Body/Cookies"] --> SSRF["SSRF-Schutz (bs-core)"]
    SSRF --> HTTP["Stealth-HTTP-Client (--impersonate)"]
    HTTP --> SEL["bs-extract (main_only / CSS / regex)"]
    SEL --> AI{"Optionales local_ai-Sidecar?"}
    AI -- "Aus (Standard) / nicht vorhanden" --> FMT["Format nach Endung (.md/.txt/.html/.json)"]
    AI -- "Konfiguriert" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> FMT
    FMT --> FILE["Ausgabedatei auf Festplatte"]
```

### CLI-Syntax & Flags

```bash
bs extract <get|post|put|delete> <URL> <OUT_FILE> \
  [-s|--css-selector <SELECTOR>] [--main-only <true|false>] \
  [-H|--header "Key: Value"] [-d|--data <BODY>] [-j|--json <JSON_BODY>] \
  [--cookies "k=v; ..."] [--impersonate <PROFILE>] [--timeout <SECS>]
```

| Flag | Standard | Beschreibung |
| --- | --- | --- |
| `<METHOD>` | erforderlich | HTTP-Methode: `get`, `post`, `put` oder `delete`. |
| `<URL>` | erforderlich | Ziel-URL (`http://` oder `https://`). |
| `<OUT_FILE>` | erforderlich | Pfad der Ausgabedatei. Die Endung (`.md`, `.txt`, `.html`, `.json`) wählt das Format. |
| `-s`, `--css-selector <SEL>` | keiner | Optionaler CSS-Selektor-Filter. |
| `--main-only <BOOL>` | `true` | Behält nur den dominanten Haupt-/Artikelinhalt. |
| `-H`, `--header <HDR>` | keiner | Zusätzlicher `"Key: Value"`-Request-Header (wiederholbar). |
| `-d`, `--data <STR>` | keiner | Request-Body als Text für `post` oder `put`. |
| `-j`, `--json <JSON>` | keiner | JSON-Request-Body für `post` oder `put`. |
| `--cookies <STR>` | keiner | Cookie-Header-String (`"name1=val1; name2=val2"`). |
| `--impersonate <PROF>` | `safari` | Browser-TLS-Imitationsprofil. |
| `--timeout <SECS>` | `30` | Request-Timeout in Sekunden. |

Hinweis: `bs extract` verwendet Sekunden für `--timeout`, während `bs fetch` Millisekunden nutzt.

### MCP-Tool & JSON-Beispiel

In MCP (`full`, `discover` oder `custom`) führt das Tool `extract` eine GET-Anfrage aus und unterstützt CSS-Selektoren sowie reguläre Ausdrücke direkt im Arbeitsspeicher (es gibt Text zurück statt eine Datei zu schreiben).

```json
{
  "name": "extract",
  "arguments": {
    "url": "https://example.com/pricing",
    "format": "markdown",
    "css_selector": "main table",
    "main_content_only": true
  }
}
```

Beispielausgabe (bei Verwendung von `regex`):

```text
Starter: $0/month
Pro: $19/month
```

Zusätzliche MCP-`extract`-Parameter: `regex`, `raw`, `outline`, `no_links` und `max_chars`.

### `config.toml`-Schalter

```toml
[features.fetch]
enabled = true
extract = true
```

### Caching, Rate-Limits & selbstheilende Fehler

- `bs extract` und das MCP-Tool `extract` führen immer Live-Anfragen aus und lesen nicht aus `PageCache`, da Header, Methoden, Selektoren oder Regex-Muster je Aufruf variieren können.
- Der SSRF-Schutz blockiert Anfragen an Loopback-, private, Link-Local- oder Cloud-Metadaten-Adressen.

Beispiel für eine selbstheilende Fehlerhülle:

```json
{
  "error": "invalid URL",
  "why": "extract requires a valid http:// or https:// URL.",
  "suggestion": "Include the scheme and hostname before the output file path.",
  "example": "bs extract get https://example.com page.md"
}
```

### Optionale lokale KI-Sidecar-Hooks (`Vision, OCR & Embeddings`)

Für Teams, die lokale Vision-Modelle zur Web-Extraktion als Sidecar einsetzen möchten, bietet `bs-core` reine Rust-JSON-over-stdio-Hooks für:

- **`compact_extract`** (Extraktion / Embeddings / Routing)
- **`ocr_mobile`** (dediziertes OCR)
- **`vision_model`** (Vision-OCR & Szenenbeschreibung bei `tier = "high"`)

Alle Hooks stehen standardmäßig auf **`off`** — mit null mitgelieferten Modellgewichten, null C-FFI und null automatischen Downloads. Fehlende oder deaktivierte Sidecars liefern `LocalAiOutcome::Fallback` und fallen sauber auf `bs-extract` / `BM25F` zurück. Siehe [Konfiguration](../../../docs/config.md).

### Ehrliche Grenzen ohne API-Keys

`bs extract` benötigt für öffentliche Endpoints keine API-Keys. Es führt keine clientseitigen JavaScript-Frameworks aus, um leere HTML-Hüllen zu hydrieren, und umgeht keine Login-Schranken, sofern Sie nicht Ihre eigenen autorisierten Header oder Cookies mitgeben.

### Häufige Fragen (FAQ)

**Wie entscheidet `bs extract`, welches Format gespeichert wird?**
Anhand der Dateiendung von `<OUT_FILE>`: `.md`, `.txt`, `.html` oder `.json`.

**Kann ich eine POST-Anfrage mit JSON über die CLI senden?**
Ja: `bs extract post https://httpbin.org/post out.json -j '{"hello":"world"}'`.

**Schreibt das MCP-Tool `extract` Dateien auf die Festplatte?**
Nein. Das MCP-Tool gibt den extrahierten Text direkt an den Aufrufer zurück und unterstützt neben `css_selector` auch `regex`.

Zurück zum [Dokumentationsindex](../../../docs/README.md).
