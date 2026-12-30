# Beast Search `search` und `search-batch`: Web-Metasuche ohne API-Keys

`bs search` führt eine parallele Metasuche über öffentliche Suchmaschinen aus und liefert deduplizierte Titel, URLs und Snippets ganz ohne API-Keys. `bs search-batch` führt bis zu fünf Suchanfragen nacheinander aus und gibt pro Anfrage deduplizierte Ergebnisse in einem einzigen Aufruf zurück.

## Teil 1 — Produktüberblick

Verlässliche Weblinks aus dem Terminal oder einem KI-Assistenten zu finden, bedeutet meist: bezahlte Such-APIs registrieren, monatliche Kontingente überwachen und Zugangsdaten rotieren. Sobald eine einzelne Suchmaschine Anfragen drosselt oder wenig liefert, brechen Skripte ab und Agenten-Workflows bleiben stehen.

`bs search` ist ein Open-Source-Websuchwerkzeug für den Zugang ohne API-Keys in einer einzigen schnellen Binärdatei. Sie stellen Ihre Frage einmal, und Beast Search fragt mehrere öffentliche Suchmaschinen parallel ab, führt doppelte Links zusammen und liefert sauberen Text oder strukturierte Ausgaben mit hoher Genauigkeit und geringer Latenz.

**Für wen `bs search` gedacht ist:**
- **Entwickler**, die aktuelle Dokumentation, Release Notes und Bibliotheksreferenzen direkt im Terminal prüfen.
- **Researcher & Analysten**, die mit der Batch-Suche schnell mehrere Blickwinkel erkunden, ohne Browser-Tabs zu jonglieren.
- **KI-Agenten & Automatisierungen**, die Antworten auf frischen, deduplizierten Weblinks ohne bezahlte Such-API-Kontingente aufbauen.

---

## Teil 2 — Technische Referenz

### Architekturdiagramm

```mermaid
flowchart LR
    Q["Anfrage / Anfragen (1..=5)"] --> CLI["bs search / search-batch"]
    Q --> MCP["MCP-Tool: search / search_batch"]
    CLI --> ENG["MetaSearchEngine (parallele Engines)"]
    MCP --> ENG
    ENG --> COOLDOWN["Engine-spezifisches Cooldown & Retry-Schutz"]
    COOLDOWN --> DEDUP["Deduplizierung & RRF-Ranking"]
    DEDUP --> FMT["Text (500-Zeichen-Snippets) oder JSON"]
```

### CLI-Syntax & Flags

`bs search`:

```bash
bs search <QUERY> [--limit <1..=20>] [--json]
```

| Flag | Standard | Beschreibung |
| --- | --- | --- |
| `<QUERY>` | erforderlich | Suchanfrage. |
| `--limit <N>` | `8` | Maximale Anzahl an Ergebnissen (`1..=20`). |
| `--json` | `false` | Strukturiertes JSON statt Klartext ausgeben. |

`bs search-batch`:

```bash
bs search-batch <QUERY_1> [QUERY_2 ... QUERY_5] [--limit <1..=20>] [--json]
```

| Flag | Standard | Beschreibung |
| --- | --- | --- |
| `<QUERIES>` | erforderlich | Eine bis fünf Suchanfragen (`1..=5`). |
| `--limit <N>` | `8` | Maximale Anzahl an Ergebnissen pro Anfrage (`1..=20`). |
| `--json` | `false` | Strukturiertes JSON statt Klartext ausgeben. |

Globale Kompaktierungs-Flags (`--text-only`, `--max-chars`, `--budget-tokens`) gelten ebenfalls für die Klartextausgabe.

### Eingabeformen

- Standard-Keywords: `bs search "tokio select cancel safety"`
- Domain-Eingrenzung mit Standard-Suchsyntax: `bs search "async trait site:docs.rs"`
- MCP-Parameter `scope`: Sieht `scope` wie ein Hostname aus (z. B. `docs.rs`), hängt Beast Search automatisch `site:docs.rs` an die Anfrage an.
- Nicht unterstützte Bang-Syntax (`!!`) wird frühzeitig mit einer klaren Fehlermeldung abgelehnt, statt fehlerhafte Anfragen zu versenden.

### MCP-Tools & JSON-Beispiele

`search` ist in jedem MCP-Modus (`lean`, `discover`, `full`, `custom`) aktiv. `search_batch` ist in `full`, `discover` oder bei expliziter Auflistung in `custom` verfügbar.

Aufruf von `search`:

```json
{
  "name": "search",
  "arguments": {
    "query": "rust clap derive subcommand",
    "limit": 5,
    "scope": "docs.rs"
  }
}
```

Beispielausgabe (Klartext vom MCP-Tool):

```text
1. clap - Rust
   https://docs.rs/clap/latest/clap/
   A simple to use, efficient, and full-featured Command Line Argument Parser.

2. Subcommand in clap - Rust
   https://docs.rs/clap/latest/clap/trait.Subcommand.html
   Parse a sub-command into a user-defined enum.
```

Aufruf von `search_batch`:

```json
{
  "name": "search_batch",
  "arguments": {
    "queries": ["rust serde_json value", "rust toml crate docs"],
    "limit": 5
  }
}
```

### `config.toml`-Schalter

```toml
[features.search]
enabled = true      # Enable bs search
batch = true        # Enable bs search-batch
safe_search = false # Prefer safe-search filtering when supported by engines
```

Über die CLI aktualisieren:

```bash
bs config set features.search.safe_search true
```

### Caching, Rate-Limits & selbstheilende Fehler

- Suchanfragen sind auf `1..=20` Ergebnisse begrenzt (`DEFAULT_LIMIT = 8`, `MAX_LIMIT = 20`), und `search_batch` akzeptiert höchstens `5` Anfragen pro Aufruf (`MAX_BATCH_QUERIES = 5`).
- Snippets werden auf `500` Zeichen gekürzt (`MAX_SNIPPET = 500`), damit Ausgaben in KI-Kontextfenstern berechenbar bleiben.
- Fällt eine Engine aus, laufen die übrigen weiter; liefern alle Engines nichts zurück, meldet Beast Search, welche Engines warum fehlgeschlagen sind.

Beispiel für eine selbstheilende Fehlerhülle (`--json`):

```json
{
  "error": "empty search query",
  "why": "search requires a non-empty query string.",
  "suggestion": "Pass a keyword or phrase after `bs search`.",
  "example": "bs search \"rust async runtime\" --limit 5"
}
```

### Ehrliche Grenzen ohne API-Keys

Da `bs search` öffentliche Suchendpoints ohne API-Keys abfragt, können einzelne Engines geteilte IPs gelegentlich drosseln oder bei zu engen Anfragen null Treffer liefern. Nutzen Sie `bs search-batch` sparsam (bis zu 5 Anfragen) und kombinieren Sie es mit `bs fetch`, um maßgebliche Seiten direkt zu lesen.

### Häufige Fragen (FAQ)

**Braucht `bs search` einen Google-, Bing- oder Brave-API-Key?**
Nein. Es fragt öffentliche Suchmaschinen parallel ab — ohne API-Keys oder Registrierung.

**Wie viele Anfragen kann ich in `bs search-batch` ausführen?**
Bis zu 5 Anfragen pro Befehl mit 1 bis 20 Ergebnissen pro Anfrage.

**Wie grenze ich Ergebnisse auf eine einzelne Website ein?**
Verwenden Sie `site:example.com` in Ihrer CLI-Anfrage oder übergeben Sie `"scope": "example.com"` im MCP-Tool `search`.

Zurück zum [Dokumentationsindex](../../../docs/README.md).
