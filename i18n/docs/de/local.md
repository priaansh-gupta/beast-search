# Lokale Dateisuche, schreibgeschützte Datei-Analyse & KI-Sitzungen (`bs local`)

`bs local` (Aliase `bs find` / `bs files`) durchsucht lokale Projektdateien per Fuzzy-Pfad, Tantivy-BM25-Inhalt oder Hybrid-Ranking, überwacht freigegebene Verzeichnisse live, durchsucht lokale KI-Coding-Sitzungslogs von neun Anbietern und bietet **100 % schreibgeschützte Datei-Intelligenz** (`--props`, `--all-drives`, `--list-archive`, `--duplicates`, `--scan`, `--check-scanners`). Es erzwingt eine Fail-closed-Allowlist `allow_local_roots` und blockiert sensible Pfade wie `.git`, `.ssh`, `.env*` und Zugangsdatendateien.

## Teil 1 — Produktüberblick

Eine bestimmte Notiz, eine Einstellung, eine getarnte Datei oder eine vergessene Debugging-Sitzung auf einem vollen Rechner zu finden, sollte weder das Hochladen Ihres Home-Ordners in die Cloud noch einen schweren Hintergrund-Indexer erfordern.

Beast Search liefert schnelle, schreibgeschützte lokale Datei-Intelligenz, die vollständig gesperrt bleibt, bis Sie ausdrücklich freigeben, welche Ordner gelesen werden dürfen. Einmal aktiviert, durchsuchen Sie Dateinamen und Inhalte, blicken ohne Entpacken in Archive, finden Duplikate, starten Sicherheitsprüfungen und rufen vergangene KI-Assistenten-Sitzungen ab — ganz ohne destruktive Aktionen.

Für wen es gedacht ist:

- **Entwickler**, die Code, Notizen und frühere KI-Coding-Sitzungen ohne Cloud-Indizierung durchsuchen.
- **Sicherheitsbewusste Nutzer**, die Duplikate, getarnte Dateitypen und verdächtige Inhalte lokal erkennen.
- **Researcher & Power-User**, die lokale Archive strikt schreibgeschützt durchsuchbar halten.

---

## Teil 2 — Technische Referenz

### Architekturdiagramm

```mermaid
flowchart LR
    A["bs local / find / files (CLI / MCP)"] --> B{"Untermodus"}
    B -- "--sessions" --> C["Sitzungserkennung (9 Anbieter)"]
    C --> D["Filter für sensible Pfade"]
    D --> E["Fuzzy- / Snippet-Ranker (<=8 MiB/Datei)"]
    B -- "intel flags" --> INTEL["Schreibgeschützte Analyse (bs-local::intel)"]
    INTEL --> IP["--props (SHA-256 + MIME-Spoof-Erkennung)"]
    INTEL --> IA["--all-drives / --list-archive / --duplicates"]
    INTEL --> IS["--scan (YARA-ähnlich + git-Badge) / --check-scanners"]
    B -- "search / --watch" --> F["SecurityPolicy (fail-closed allow_local_roots)"]
    F --> G{"Blockiert (.git/.ssh/keys)?"}
    G -- Ja --> H["LocalError::SensitivePathDenied"]
    G -- Nein --> I{"--watch?"}
    I -- Ja --> J["LocalWatcher (Live-Events)"]
    I -- Nein --> K["Fuzzy / Tantivy BM25 / Hybrid"]
    E --> O["Text- oder JSON-Ausgabe"]
    IP --> O
    IA --> O
    IS --> O
    J --> O
    K --> O
```

### Exakte CLI-Syntax & Flags

```text
bs local [OPTIONS] [QUERY]
```

| Flag / Arg | Standard | Beschreibung |
| --- | --- | --- |
| `[QUERY]` | erforderlich außer bei `--watch` oder `--sessions` | Suchanfrage. |
| `--sessions` | `false` | Durchsucht lokale KI-Coding-Sitzungslogs (`claude`, `claude-desktop`, `codex`, `cursor`, `antigravity`, `pi`, `prime-agent`, `aistudio`, `gemini-cli`). |
| `--allow-local-root <PATH>` | `config.toml` | Wiederholbares erlaubtes Stammverzeichnis (Aliase: `--root`, `--path`). |
| `--watch` | `false` | Streamt Live-Dateisystemereignisse aus erlaubten Roots bis `Ctrl+C`. |
| `--mode <MODE>` | `hybrid` | Suchmodus: `fuzzy` (`path`), `bm25` (`content`) oder `hybrid`. |
| `--limit <N>` | `25` | Maximale Anzahl zurückgegebener Ergebnisse. |
| `--props <PATH>` | keiner | Schreibgeschützte Eigenschaften: ISO-8601-UTC-Zeitstempel, Flags, SHA-256 (`<=64 MiB`), UTF-8-Vorschau (`2 KiB`) und Magic-Byte-MIME-Spoof-Erkennung. |
| `--all-drives` | `false` | Listet eingebundene Laufwerke auf dem Host auf. |
| `--list-archive <PATH>` | keiner | Schreibgeschützte Archivauflistung für `.zip`, `.tar` und `.tar.gz` (null Entpacken; meldet `zip-slip`, absolute Pfade, Laufwerkspräfixe und Nullbytes). |
| `--duplicates` | `false` | Größenbasierte Duplikatsuche; berechnet Streaming-SHA-256 nur bei Größenkollisionen. |
| `--scan <PATH>` | keiner | Reiner Rust-Heuristik-/Signatur-Scan mit YARA-ähnlichen Regeln und Git-Status-Badge (**lädt Dateien niemals hoch und führt sie niemals aus**). |
| `--check-scanners` | `false` | Schreibgeschützte Existenzprüfung für installierte lokale AV-Scanner (werden nie ausgeführt). |
| `--json` | `false` | Strukturiertes JSON statt formatierter Textzeilen ausgeben. |

Häufige Beispiele:

```bash
# Hybrid path + BM25 content search inside the current repo
bs local "Cargo.toml" --root . --json

# BM25 content-only search across two approved roots
bs local "SlidingWindowCounter" --allow-local-root ./crates --allow-local-root ./docs --mode bm25

# Fuzzy path lookup
bs local "install_mcp" --root ./crates --mode fuzzy --limit 10

# Search local AI coding session logs across supported providers
bs local "mcp_mode" --sessions --json

# Watch approved roots for live file changes (JSONL events)
bs local --watch --root ./crates --json
```

### MCP-Tool-Aufruf & Ausgabe

Tool-Name: `local` (verfügbar in `bs_run` (1-tool MCP, `53` actions), `bs_run` (1-tool MCP, `53` actions) oder ``bs_run` --tools local`). Verwendet die Liste `allow_local_roots` aus `config.toml`.

Beispiel einer `tools/call`-Anfrage:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "local",
    "arguments": {
      "query": "SlidingWindowCounter",
      "mode": "hybrid",
      "limit": 5
    }
  }
}
```

Beispiel einer JSON-Struktur (aus `bs local --json`):

```json
{
  "path_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 82
    }
  ],
  "content_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 6.42,
      "snippet": "pub struct SlidingWindowCounter",
      "modified_unix": 1734758400
    }
  ],
  "warnings": []
}
```

### `config.toml`-Schalter

Standardmäßig stehen alle `features.local.*`-Werte nach dem Prinzip der geringsten Rechte auf `false`:

```toml
allow_local_roots = []

[features.local]
enabled = false
watch = false
ai_sessions = false
```

Mit `bs config set` aktualisieren:

```bash
bs config set allow_local_roots "/path/to/repo"
bs config set features.local.enabled true
bs config set features.local.watch true
bs config set features.local.ai_sessions true
```

### Caching, Grenzen & Sicherheitsregeln

- **Fail-closed-Roots:** Ist `allow_local_roots` leer und wurde kein `--allow-local-root` / `--root` / `--path` angegeben, lehnt `SecurityPolicy` allgemeine Dateisuchen mit `RootNotAllowed` ab.
- **Denylist für sensible Pfade:** Blockiert bedingungslos die Verzeichnisbestandteile `.git`, `.ssh`, `.gnupg`, `.aws`, `.kube`, `.azure`; die exakten Dateinamen `.netrc`, `.npmrc`, `.pypirc`, `.htpasswd`, `credentials`, `credentials.json`, `secrets.json`, `secrets.yaml`, `secrets.yml`, `id_rsa`, `id_ed25519`, `id_ecdsa`, `id_dsa`, `authorized_keys`, `known_hosts`; sowie die Endungen `.pem`, `.key`, `.p12`, `.pfx`, `.kdbx`.
- **Schutz vor Symlink-Ausbrüchen:** Kanonisiert Pfade vor Containment-Prüfungen und normalisiert Windows-Laufwerksbuchstaben, Verbatim-Präfixe (`\\?\`) und UNC-Pfade.
- **Indizierungsgrenzen:** Tantivy BM25 überspringt Binärdateien und begrenzt indizierte Dateien auf `2 MiB` (`DEFAULT_MAX_INDEX_FILE_BYTES`). Die maximale Anfragelänge beträgt `2,048` Zeichen.
- **Sitzungslog-Grenzen:** `--sessions` durchsucht bis zu `20,000` Dateien, maximale Verzeichnistiefe `12` und `8 MiB` je Datei und behält bis zu `500` nicht-fatale Warnungen.
- **Beispiel für selbstheilenden Fehler:** Der Aufruf von `bs local` ohne Anfrage, `--sessions` oder `--watch` liefert eine klare Korrekturmeldung:

```text
Error: bs local requires <query> or --sessions / --watch
```

### Ehrliche Grenzen ohne API-Keys

- `bs local` arbeitet zu 100 % lokal — ohne API-Keys und ohne Netzwerkaufrufe.
- Es führt kein OCR auf gescannten PDFs oder Bildern durch, solange kein optionales externes `local_ai`-Backend explizit konfiguriert wird (`local_ai.tier` steht standardmäßig auf `off`).
- Binärdateien, Dateien über `2 MiB` und sensible Dotfiles werden übersprungen statt indiziert.

### FAQ

**Scannt `bs local` standardmäßig meinen gesamten Home-Ordner?**
Nein. `features.local.enabled` ist standardmäßig `false` und `allow_local_roots` ist leer; Sie müssen `--root` / `--allow-local-root` explizit angeben oder Verzeichnisse in `config.toml` eintragen.

**Welche KI-Coding-Assistenten durchsucht `--sessions`?**
<!-- sanitize:comparison-start -->
Es findet lokale Logs von Claude Code (`~/.claude/projects`), Claude Desktop, OpenAI Codex (`~/.codex/sessions`), Cursor, Antigravity (`~/.gemini/antigravity/brain`), Pi, Prime Agent, Google AI Studio und Gemini CLI.
<!-- sanitize:comparison-end -->

**Kann ich `bs local` innerhalb von MCP nutzen?**
Ja, aber erst nachdem Sie erlaubte Verzeichnisse zu `allow_local_roots` in `config.toml` hinzugefügt und das Tool `local` im Modus `full`, `discover` oder `custom` aktiviert haben.

## Schreibgeschützte Datei-Intelligenz (`bs find` / `bs files`)

Zusätzlich zu Fuzzy-/BM25-Suche, `--watch` und `--sessions` liefert `bs-local::intel` **100 % schreibgeschützte** Datei-Intelligenz ohne stille destruktive Aktionen:

- **Umfangreiche Eigenschaften (`--props`):** Zeitstempel (ISO-8601 UTC), Datei-Flags, Streaming-SHA-256 (begrenzt auf `64 MiB`), UTF-8-Vorschau (`2 KiB`) und **Magic-Byte-MIME-Spoof-Erkennung** (`check_extension_spoof` meldet getarnte PE-/ELF-/Skript-Dateien).
- **Laufwerksauflistung (`--all-drives`):** Listet alle auf dem Host eingebundenen Laufwerke.
- **Archiv-als-Ordner-Ansicht (`--list-archive`):** Schreibgeschützte Auflistung für `.zip`, `.tar` und `.tar.gz` (null Entpacken auf die Festplatte; meldet `zip-slip`, absolute Pfade, Windows-Laufwerkspräfixe und Nullbytes).
- **Duplikatsuche (`--duplicates`):** Erst Größen-Bucketing, dann Streaming-SHA-256 nur bei Größenkollisionen.
- **Lokaler Bedrohungs- & Signaturscan (`--scan` & `--check-scanners`):** Reiner Rust-Scanner mit eigenen YARA-ähnlichen Regeln, Git-Status-Badges und schreibgeschützter Prüfung installierter lokaler AV-Scanner (**lädt Dateien niemals hoch und führt sie nie automatisch aus**).
- **Sicherheitssperre:** Jede künftige verändernde Aktion erfordert einen expliziten `FileActionPlan` plus doppelte Bestätigung über `ActionConfirmToken`.

```bash
# Inspect file metadata, SHA-256, and magic-byte MIME spoof check
bs local --props ./suspicious.pdf --json

# List mounted drives (read-only)
bs local --all-drives --json

# Inspect an archive without extracting to disk
bs local --list-archive ./bundle.tar.gz

# Find duplicate files under an approved root
bs local --duplicates --root ./docs --json

# Pure-Rust heuristic / YARA-like scan + check installed local AV binaries
bs local --scan ./download.bin --json
bs local --check-scanners
```

Zurück zum [Dokumentationsindex](../../../docs/README.md).
