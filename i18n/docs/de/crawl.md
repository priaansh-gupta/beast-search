# Beast Search `crawl`: Begrenzter Website-Crawler mit Checkpoint-Fortsetzung

`bs crawl` durchläuft eine Website ausgehend von einer Start-URL mit begrenztem Speicher, parallelen Workern, automatischer Drosselung und optionalen `redb`-Checkpoints für Pause und Fortsetzung. Gefundene Seiten werden als JSONL, CSV oder Markdown exportiert.

## Teil 1 — Produktüberblick

Eine Dokumentationsseite oder Wissensdatenbank Seite für Seite zu archivieren ist langsam, und naive rekursive Skripte sprengen schnell den Speicher oder überlasten Zielserver. Bricht ein Crawl nach Hunderten Seiten auf halbem Weg ab, kostet ein Neustart Zeit und Bandbreite.

Beast Search bietet kontrolliertes, begrenztes Website-Crawling direkt auf Ihrem Rechner. Legen Sie Tiefenlimit, Seitenobergrenze und Worker-Anzahl fest; Anfragen bleiben höflich getaktet innerhalb Ihrer erlaubten Domains und werden sauber zum Lesen oder Indexieren exportiert — inklusive Checkpoints zum Pausieren und Fortsetzen, ohne bereits erledigte Seiten erneut zu laden.

Für wen es gedacht ist:

- **Dokumentationsteams**, die strukturierte Wissensdatenbanken spiegeln und die Seitenabdeckung prüfen.
- **Such- & KI-Ingenieure**, die lokale Retrieval-Korpora aufbauen, ohne einen Container-Cluster auszurollen.
- **Researcher & Analysten**, die gezielte Website-Bereiche sauber ohne Cloud-Abrechnung pro Seite archivieren.

---

## Teil 2 — Technische Referenz

### Architekturdiagramm

```mermaid
flowchart LR
    SEED["Start-URL"] --> Q["Begrenzte Frontier-Queue"]
    Q --> ROB["robots.txt- & Domain-Filter"]
    ROB --> W["Parallele Worker (Standard 4)"]
    W --> FETCH["bs-core Stealth-Fetch + AutoThrottle"]
    FETCH --> EXT["bs-extract (optionaler CSS-Selektor)"]
    FETCH --> DB["Optionaler redb-Checkpoint (--crawldir)"]
    DB -. "fortsetzen" .-> Q
    EXT --> OUT["Export (.jsonl / .csv / .md)"]
```

### CLI-Syntax & Flags

```bash
bs crawl <URL> [--depth <N>] [--max-pages <N>] [--concurrency <N>] \
  [--out <PATH>] [--format <jsonl|csv|md>] [--crawldir <DIR>] \
  [--robots] [--allowed-domain <DOMAIN>] [-s|--css-selector <SELECTOR>] [--json]
```

| Flag | Standard | Beschreibung |
| --- | --- | --- |
| `<URL>` | erforderlich | Start-URL für den Crawl. |
| `--depth <N>` | `2` | Maximale Linktiefe ab der Start-URL. |
| `--max-pages <N>` | `500` | Maximale Gesamtanzahl abzurufender Seiten. |
| `--concurrency <N>` | `4` | Anzahl paralleler Crawl-Worker. |
| `--out <PATH>` | keiner | Pfad der Ausgabedatei (`.jsonl`, `.csv` oder `.md`). |
| `--format <FMT>` | abgeleitet | Explizites Ausgabeformat (`jsonl`, `csv` oder `md`). |
| `--crawldir <DIR>` | keiner | Checkpoint-Verzeichnis für den `redb`-Pause-/Fortsetzungszustand. |
| `--robots` | `false` | `robots.txt`-Anweisungen beachten. |
| `--allowed-domain <DOM>` | Start-Host | Crawl auf erlaubte Domain(s) beschränken (wiederholbar). |
| `-s`, `--css-selector <SEL>` | keiner | Optionaler CSS-Selektor zur Eingrenzung der Seitenextraktion. |
| `--json` | `false` | Zusammenfassende Crawl-Statistiken als JSON ausgeben. |

### Status des MCP-Tools

Website-Crawling ist bewusst ein CLI-Befehl (`bs crawl`) und kein MCP-Tool, damit langlaufende Crawls keine interaktiven KI-Sitzungen blockieren. Für schnelle, begrenzte Mehrseiten-Workflows in MCP kombinieren Sie `map` mit `fetch_batch` (bis zu 8 URLs) oder `batch` (bis zu 32 DAG-Schritte).

### `config.toml`-Schalter

```toml
[features.fetch]
enabled = true
crawl = true
```

### Caching, Rate-Limits & selbstheilende Fehler

- Der Crawl-Zustand wird nur persistiert, wenn `--crawldir` angegeben ist — über eine eingebettete `redb`-Datenbank in diesem Verzeichnis.
- AutoThrottle passt den Abstand zwischen Anfragen dynamisch an, um den Zielserver zu schonen.
- `--allowed-domain` verhindert das Abwandern auf fremde Domains, und `--robots` setzt `robots.txt`-Regeln durch.

Beispiel für eine selbstheilende Fehlerhülle (`--json`):

```json
{
  "error": "invalid URL",
  "why": "crawl requires a valid http:// or https:// seed URL.",
  "suggestion": "Provide a full seed URL starting with https:// or http://.",
  "example": "bs crawl https://example.com --depth 2 --max-pages 50 --out site.jsonl"
}
```

### Ehrliche Grenzen ohne API-Keys

`bs crawl` benötigt weder API-Keys noch einen externen Datenbankserver. Es parst HTML-Links statt clientseitige JavaScript-Router auszuführen; reine JavaScript-SPAs liefern daher möglicherweise weniger Routen, sofern sie nicht in einer Sitemap stehen.

### Häufige Fragen (FAQ)

**Wie setze ich einen unterbrochenen Crawl fort?**
Übergeben Sie beim nächsten Lauf dasselbe Verzeichnis `--crawldir <DIR>`. Beast Search liest abgeschlossene URLs aus dem `redb`-Checkpoint und arbeitet die verbleibende Queue ab.

**Welche Exportformate werden unterstützt?**
`jsonl`, `csv` und `md` — entweder aus der Endung von `--out` abgeleitet oder explizit über `--format` festgelegt.

**Warum ist `crawl` nicht als MCP-Tool verfügbar?**
Das Crawlen von Hunderten Seiten kann Minuten dauern. Nutzen Sie in MCP-Sitzungen `map` zum Entdecken von URLs und `fetch_batch` zum gezielten Lesen der benötigten Seiten.

Zurück zum [Dokumentationsindex](../../../docs/README.md).
