# Git-Intelligenz (`bs git`)

`bs git` ist eine schlüssellose Multi-Forge-CLI für **Git-Intelligenz** und **`codebase pagerank architecture map rust cli`**. Sie verwandelt öffentliche Repositories oder lokale Verzeichnisse in LLM-fähige Zusammenfassungen (`--ingest`, `--compress`), Mermaid-Moduldiagramme (`--diagram`), Modul-Wikis (`--wiki`), 4-Schicht-Personalized-PageRank-Architekturkarten (`--arch`) und reine Rust-Systemdesign-ADRs mit Kapazitätsplanung (`--advise`).

Zurück zum [Dokumentationsindex](../../../docs/README.md) · [Dokumentationssuche](../../../docs/docs.md) · [Pakete](../../../docs/pkg.md)

## Teil 1 — Produktüberblick

Sich in eine fremde Codebasis einzuarbeiten dauert oft eine Stunde voller Ordnerklicks, verschachtelter Dateien und Rätselraten darüber, welches Modul welches importiert. Wenn ein KI-Assistent eine Bibliothek erklären, ihre Architektur abbilden oder ein Architecture Decision Record entwerfen soll, verschwendet manuelles Kopieren wertvollen Kontext und verfehlt das große Ganze.

Beast Search verwandelt jedes lokale oder öffentliche Repository in Sekunden in eine kompakte Übersicht. Erzeugen Sie eine gewichtete Karte der wichtigsten Symbole und Schichten oder entwerfen Sie ein praxisnahes ADR samt Abwägungen zu Speicher, Caching, Skalierung und einem anschaulichen Diagramm.

Für wen es gedacht ist:

- **Ingenieure**, die sich ohne langwierige manuelle Suche schnell in fremde Bibliotheken und Open-Source-Projekte einarbeiten.
- **Architekten & Tech-Leads**, die rasch klare Architekturentscheidungen und System-Trade-offs dokumentieren.
- **KI-Coding-Agenten**, die große Repositories kompakt navigieren, statt ganze Dateien in den Kontext zu stopfen.

---

## Teil 2 — Technische Referenz

### Architektur

```mermaid
flowchart LR
    Input["Ziel (owner/repo, Multi-Forge-URL, lokaler Pfad oder Anfrage)"] --> Dispatch["CLI: bs git / MCP: git"]
    Dispatch -->|"ingest / diagram / wiki"| Loader["Repo-Quelllader (Archiv oder lokales FS)"]
    Dispatch -->|"--arch"| PPR["4-Schicht Personalized PageRank (alpha=0.85, 25 Iterationen)"]
    Dispatch -->|"--advise"| Adv["Reiner Rust-Systemdesign-Berater (ADR + Sizing + Mermaid)"]
    Dispatch -->|"--search / --awesome"| Reg["Registry-Suche (GitHub, crates.io, npm, PyPI)"]
    Loader --> Parse["AST- / Import-Scanner & Filter"]
    Parse --> OutDigest["LLM-Digest (--compress)"]
    Parse --> OutDiag["Mermaid-Moduldiagramm"]
    Parse --> OutWiki["Modul-Wiki & llms.txt"]
    PPR --> OutArch["Skelettierte Symbolkarte (--budget-tokens)"]
    Adv --> OutAdv["1-Seiten-ADR + CAP/PACELC + flowchart LR"]
    Reg --> OutList["Gerankte Ergebnisse (Text oder --json)"]
```

### CLI-Syntax & Flags

```text
bs git <target> [target_arg] [OPTIONS]
```

| Flag | Standard | Zweck |
| :--- | :--- | :--- |
| `<target>` | erforderlich | Repo-Slug (`owner/repo`), URL (Multi-Forge), lokaler Pfad oder Aktionsalias (`search`, `ingest`, `diagram`, `wiki`). |
| `[target_arg]` | keiner | Zielargument bei Verwendung eines Aktionsalias (z. B. `bs git search tokio`). |
| `--ingest` | Standardmodus | Liest das Repository als LLM-fähige Zusammenfassung ein. |
| `--compress` | `false` | Entfernt Kommentare und Leerzeilen, um den Digest zu verkleinern. |
| `--diagram` | `false` | Erzeugt ein Mermaid-Architekturdiagramm der Module/Imports. |
| `--wiki` | `false` | Erzeugt ein Modul-Wiki und einen `llms.txt`-Index. |
| `--arch` | `false` | Erstellt eine 4-Schicht-Personalized-PageRank-Symbolkarte (`alpha=0.85`, 25 Power-Iterationen über Import-/Def-/Ref-Kanten) mit skelettierter Einpassung und Token-Budget-Kappung. |
| `--budget-tokens <N>` | keiner | Begrenzt das Token-Budget (besonders hilfreich mit `--arch` und `--ingest`). |
| `--advise` | `false` | Erzeugt ein 1-Seiten-ADR mit Speicher-/API-/Cache-/Queue-Trade-offs, CAP/PACELC-Einordnung, Fehlermodi, QPS-/Speicher-/Egress-Dimensionierung und Mermaid-Diagramm (`flowchart LR`). |
| `--search <ecosystem>` | keiner | Durchsucht eine Paket-Registry (`github`, `crates`, `npm` oder `pypi`). |
| `--awesome` | `false` | Durchsucht kuratierte `awesome-*`-Repositories. |
| `--branch <ref>` | Standard-Branch | Optionaler Branch oder Git-Ref. |
| `--subpath <dir>` | Repo-Wurzel | Optionaler Unterpfad-Filter im Repository. |
| `--limit <n>` | `10` | Maximale Suchergebnisse. |
| `--json` | `false` | Strukturierte JSON-Ausgabe. |

### Beispiele

```bash
bs git BurntSushi/ripgrep
bs git ingest BurntSushi/ripgrep --compress --subpath crates/regex
bs git diagram https://github.com/tokio-rs/tokio --branch tokio-1.x
bs git wiki ./my-local-repo
bs git ./my-local-repo --arch --budget-tokens 4000
bs git "multi-tenant webhook queue 10k qps" --advise
bs git search "async runtime" --search crates --limit 5
bs git --awesome rust
```

### MCP-Tool

Tool-Name: `git` (verfügbar in den Modi `full`, `custom` und `discover`; Teil des **39-Tool**-Katalogs `full`).

**Anfrage:**

```json
{
  "name": "git",
  "arguments": {
    "action": "diagram",
    "target": "BurntSushi/ripgrep",
    "compress": true,
    "limit": 10
  }
}
```

**Beispielantwort (gekürzt):**

```json
{
  "target": "BurntSushi/ripgrep",
  "action": "diagram",
  "format": "mermaid",
  "content": "flowchart TD\n  rg[\"crates/core\"] --> grep[\"crates/grep\"]"
}
```

### `config.toml`-Schalter

```toml
mcp_mode = "custom"
enabled_tools = ["search", "fetch", "git"]

[output]
json = false
lean = true
ansi = true
```

### Caching, Rate-Limits & selbstheilende Fehler

- Öffentliche Forge-Endpoints erzwingen anonyme Rate-Limits pro IP. Nutzen Sie `--subpath` und `--compress` für kleine Remote-Abrufe und übergeben Sie einen lokalen Pfad, sobald ein Checkout auf der Festplatte liegt.
- Unbekannte Aktionen oder fehlerhafte Ziele liefern eine `ErrorEnvelope`:

```json
{
  "error": "config",
  "message": "Invalid target or unsupported ecosystem",
  "retry_example": "bs git search tokio --search crates --limit 5",
  "hint": "Pass owner/repo, a valid http(s) URL, a local path, or use --search github|crates|npm|pypi."
}
```

### Grenzen ohne API-Keys

- Funktioniert ohne API-Keys für öffentliche Repositories und öffentliche Registry-Suchen (`github`, `crates`, `npm`, `pypi`).
- Private Repositories werden niemals aus der Ferne abgerufen; inspizieren Sie sie lokal per Dateisystempfad.
- Starke anonyme API-Nutzung kann vorübergehend HTTP-403/429-Rate-Limits auslösen, bis das Upstream-Zeitfenster zurückgesetzt wird.

### Häufige Fragen (FAQ)

**Kann ich `bs git` auf einem privaten lokalen Repository ausführen?**
Ja. Übergeben Sie den lokalen Verzeichnispfad, etwa `bs git ./private-service --arch --budget-tokens 4000`. Alles bleibt lokal.

**Verändert `--compress` das Codeverhalten oder Bezeichner?**
Nein. Es entfernt Kommentare und überflüssige Leerzeilen zur Token-Einsparung, lässt die strukturelle Syntax aber unverändert.

[Dokumentationsindex](../../../docs/README.md)
