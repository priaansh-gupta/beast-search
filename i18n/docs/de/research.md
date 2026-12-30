# Beast Search `research`: Tiefenrecherche aus mehreren Blickwinkeln ohne LLM

`bs research` führt rekursive Mehrwinkel-Recherchen über Websuche und wissenschaftliche Papier-APIs aus, bewertet Quellen mit Domain-Diversitäts-RRF (Reciprocal Rank Fusion), komprimiert den Kontext per BM25 und erzeugt Inline-Zitate `[1]..[N]`, ohne eine LLM-API aufzurufen.

## Teil 1 — Produktüberblick

Deep-Research-Produkte binden Sie meist an Monatsabos oder verbrauchen große LLM-Token-Budgets allein dafür, Quellen zu sammeln und zu deduplizieren. Meistens haben Sie bereits einen guten Assistenten oder Ihr eigenes Urteilsvermögen; was Sie wirklich brauchen, ist ein sortiertes, zitierfähiges Belegpaket aus vielfältigen Domains.

`bs research` ist ein Open-Source-Tiefenrecherche-Werkzeug mit Zitaten und ohne API-Keys. Es erweitert Ihre Frage aus mehreren Blickwinkeln, fragt optional freie wissenschaftliche Indizes ab, balanciert Treffer über verschiedene Domains aus und kürzt Passagen passend zu Ihrem Lese- oder Assistenten-Budget. Jeder Auszug trägt ein sauberes Inline-Zitat.

**Für wen `bs research` gedacht ist:**
- **Ingenieure & Tech-Leads**, die vor Architekturentscheidungen überprüfbare Briefings aus mehreren Quellen sammeln.
- **Analysten & Studierende**, die ausgewogene Web- und Fachquellen mit direkt nutzbaren Zitaten zusammenstellen.
- **KI-Agenten & Workflows**, die schnelle lokale Quellenbeschaffung sauber von der abschließenden Synthese trennen.

---

## Teil 2 — Technische Referenz

### Architekturdiagramm

```mermaid
flowchart LR
    Q["Forschungsfrage (Tiefe 1..=3)"] --> ROUTER["LLM-freie Expansion & Intent-/Zeitraumfilter"]
    ROUTER --> WEB["Metasuche (bs-search)"]
    ROUTER --> ACAD["Akademischer Fan-out (arXiv, Europe PMC, OpenAlex)"]
    WEB --> RRF["Domain-Diversitäts-RRF (--per-domain)"]
    ACAD --> RRF
    RRF --> BM25["BM25-Passagenkompression (--budget-tokens)"]
    BM25 --> OUT["Belegpaket mit [1]..[N]-Zitaten"]
```

### CLI-Syntax & Flags

```bash
bs research <QUERY> [--depth <1..=3>] [--per-domain <N>] \
  [--no-academic] [--json] [--budget-tokens <N>]
```

| Flag | Standard | Beschreibung |
| --- | --- | --- |
| `<QUERY>` | erforderlich | Forschungsfrage oder Thema. |
| `--depth <N>` | `1` | Rekursive Expansionstiefe (`1..=3`). |
| `--per-domain <N>` | `2` | Maximale Anzahl zitierter Quellen pro Domain. |
| `--no-academic` | `false` | Deaktiviert die Abfrage wissenschaftlicher Papiere (arXiv, Europe PMC, OpenAlex). |
| `--budget-tokens <N>` | `8000` | Globales Kompaktierungs-Flag für das Token-Budget der Kompression. |
| `--json` | `false` | Strukturiertes JSON statt formatiertem Markdown ausgeben. |

### MCP-Tool & JSON-Beispiel

`research` ist in den MCP-Modi `full`, `discover` und `custom` verfügbar.

```json
{
  "name": "research",
  "arguments": {
    "query": "WebAssembly component model WASI 0.2 adoption",
    "depth": 2,
    "budget_tokens": 6000,
    "per_domain": 2,
    "academic": true,
    "window": "1y"
  }
}
```

Zusätzliche MCP-Datums- und Quellenfilter: `window` (`24h`, `7d`, `30d`, `1y`), `from` (`YYYY-MM-DD`), `to` (`YYYY-MM-DD`), `ago` (`7d`, `2w`, `3m`), `span` (`2024..2025`) und `sources`.

Beispielausgabe (gekürzt):

```markdown
## Evidence Pack: WebAssembly component model WASI 0.2 adoption

WASI 0.2 stabilized the component model interfaces for CLI and HTTP workloads [1].
Tooling across Rust and Go now targets preview2 components directly [2].

### Sources
[1] WASI 0.2 Release Notes — https://wasi.dev/
[2] Component Model Book — https://component-model.bytecodealliance.org/
```

### `config.toml`-Schalter

```toml
[features.research]
enabled = true  # Enable bs research
papers = true   # Enable bs papers
dataset = true  # Enable bs dataset
books = true    # Enable bs books
```

### Caching, Rate-Limits & selbstheilende Fehler

- Die Rekursionstiefe ist strikt auf `1..=3` begrenzt, um ausufernden Fan-out zu verhindern.
- `--per-domain` (Standard `2`) verhindert, dass eine einzelne SEO-Farm oder ein Wiki die Bibliografie dominiert.
- `--budget-tokens` (Standard `8000`) begrenzt die komprimierte Ausgabegröße für das LLM-Kontextfenster.

Beispiel für eine selbstheilende Fehlerhülle (`--json`):

```json
{
  "error": "empty query",
  "why": "research requires a non-empty question or topic.",
  "suggestion": "Provide a research topic after `bs research`.",
  "example": "bs research \"QUIC congestion control\" --depth 2 --per-domain 2"
}
```

### Ehrliche Grenzen ohne API-Keys

`bs research` nutzt keine LLMs und keine bezahlten Such-APIs. Es liefert gerankte, zitierte Auszüge statt eines von einem Modell geschriebenen Aufsatzes. Kombinieren Sie die Ausgabe mit Ihrem lokalen Assistenten oder KI-Modell für die Synthese und prüfen Sie kritische Fakten direkt unter den verlinkten Primär-URLs `[1]..[N]`.

### Häufige Fragen (FAQ)

**Benötigt `bs research` einen externen LLM-API-Key?**
Nein. Es führt LLM-freie Query-Expansion, RRF-Ranking und BM25-Kompression lokal aus.

**Welche wissenschaftlichen Quellen werden standardmäßig abgefragt?**
arXiv, Europe PMC und OpenAlex. Mit `--no-academic` (oder `"academic": false` in MCP) deaktivieren Sie den akademischen Fan-out.

**Wie begrenze ich die Anzahl der Treffer von derselben Website?**
Nutzen Sie `--per-domain 2` (oder `1` für maximale Domain-Diversität).

Zurück zum [Dokumentationsindex](../../../docs/README.md).
