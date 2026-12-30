# Beast Search MCP-Server (`bs mcp`)

`bs mcp` stellt Beast Search als Model Context Protocol (MCP)-Server über `stdio` (Standard) oder Streamable HTTP (`/mcp`) bereit. Er unterstützt vier Modi (`lean`, `discover`, `full` und `custom`) für **39 Tools**, damit Coding-Assistenten enge Kontextbudgets einhalten und dennoch alle Web-, Entwickler-, Recherche- und lokalen Funktionen erreichen.

## Teil 1 — Produktüberblick

Dutzende ausführliche Tool-Definitionen in jedes Gespräch zu laden, verbrennt das Kontextfenster eines KI-Assistenten, noch bevor Sie Ihre erste Frage stellen. Teams schalten am Ende nützliche Werkzeuge ab, nur um Platz für die eigentliche Arbeit zu behalten.

Beast Search löst Tool-Ballast mit flexiblen Freigabestufen in einem einzigen schlanken lokalen Server. Halten Sie Ihren Assistenten ultrakompakt mit nur zwei dynamischen Erkennungs-Tools, konzentrieren Sie sich strikt auf Suche und Lesen oder aktivieren Sie kompakten bzw. vollständigen Zugriff nach Bedarf — samt selbstheilender Fehlerhilfe und automatischer Kürzung übergroßer Ausgaben.

Für wen es gedacht ist:

- **Entwickler**, die KI-Coding-Assistenten schnell und fokussiert halten, ohne Prompt-Budget für ungenutzte Schemas zu verschwenden.
- **Teams & Selbsthoster**, die Cloud-API-Brücken aus mehreren Containern durch einen einzelnen lokalen Tool-Server ersetzen.
- **Agenten-Entwickler**, die spezialisierte Web-Recherche-Tools bei Bedarf entdecken und aufrufen.

---

## Teil 2 — Technische Referenz

### Architekturdiagramm

```mermaid
flowchart LR
    A["MCP-Host (IDE / Agent)"] --> B{"Transport"}
    B -- "stdio (Standard)" --> C["serve_stdio"]
    B -- "--http (/mcp)" --> D["serve_http (axum)"]
    D --> E["Auth / Host / Origin + Rate Limiter (120/60s)"]
    C --> F["McpServer (4 Modi)"]
    E --> F
    F -- "lean (1,033 Zeichen)" --> G["search + fetch"]
    F -- "discover (1,022 Zeichen, -96.3%)" --> H["search_tools + call_tool"]
    F -- "full (39 Tools, 25,680 / 12,952 kompakt)" --> I["Alle 39 Tools"]
    F -- "custom" --> J["--tools / config.toml"]
    G --> K["Work Semaphore (4) + PageCache (16 / 4 MiB / 5m TTL)"]
    H --> K
    I --> K
    J --> K
    K --> L["Tool-Crates + Spill-File-Schutz (<=8 MiB/Datei)"]
    L --> M["Selbstheilende ErrorEnvelope bei Fehlern"]
```

### Exakte CLI-Syntax & Flags

```text
bs mcp [OPTIONS]
```

| Flag | Standard | Beschreibung |
| --- | --- | --- |
| `--http` | `false` | Über Streamable HTTP (`POST /mcp`) statt `stdio` bereitstellen. |
| `--host <HOST>` | `127.0.0.1` | Bind-Host für `--http`. |
| `--port <PORT>` | `8080` | Bind-Port für `--http`. |
| `--auth-token <TOKEN>` | env `BEAST_MCP_AUTH_TOKEN` | Geteilter Bearer-Token für `--http`. |
| `--allowed-host <HOST>` | keiner | Erlaubte `Host`-Header-Werte zum Schutz vor DNS-Rebinding (wiederholbar). |
| `--no-auth` | `false` | Erlaubt unauthentifiziertes `--http` auf Nicht-Loopback-Interfaces. |
| `--mode <MODE>` | `lean` | Tool-Profil: `lean`, `discover`, `full` oder `custom`. |
| `--compact-schemas` | `false` | Entfernt ausführliche Prosa und Annotationen aus `tools/list` und Lazy-Discovery-Schemas. |
| `--tools <LIST>` | keiner | Kommagetrennte aktivierte MCP-Tools (verwendet mit `bs_run` (1-tool MCP, `53` actions)). |
| `--extended-params` | `false` | Legt `format` und `css_selector` bei `fetch` im Modus `lean` offen. |
| `--wrap-untrusted` | `false` | Umschließt externe nicht vertrauenswürdige Tool-Antworten mit expliziten Prompt-Injection-Trennmarken. |
| `--no-fallbacks` | `false` | Deaktiviert Fallback-User-Agents für Link-Vorschauen bei Blockierung. |
| `--cdp-url <WS_URL>` | keiner | Optionaler externer Chromium-WebSocket-CDP-Endpoint (`ws://...`). |

Globale Kompaktierungs-Flags gelten auch für `bs mcp`: `--text-only`, `--max-chars <N>` und `--budget-tokens <N>`.

Häufige Beispiele:

```bash
# Default stdio server in lean mode (search + fetch)
bs mcp

# 2-tool progressive-discovery router with compact schemas
bs mcp --compact-schemas

# Custom subset over stdio
bs mcp

# Streamable HTTP with Bearer auth and Host allowlist
BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080
```

### MCP-Modi & Copy-Paste-JSON

Im Modus `discover` legt `tools/list` ausschließlich `call_tool` und `search_tools` offen.

Beispiel für eine `search_tools`-Anfrage:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "search_tools",
    "arguments": {
      "query": "docs",
      "category": "dev",
      "include_schema": true,
      "limit": 5
    }
  }
}
```

Beispiel für eine `call_tool`-Anfrage:

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/call",
  "params": {
    "name": "call_tool",
    "arguments": {
      "name": "fetch",
      "arguments": {
        "url": "https://example.com"
      }
    }
  }
}
```

Standard-Snippet für die manuelle `mcpServers`-Konfiguration:

```json
{
  "mcpServers": {
    "beast-search": {
      "command": "/usr/local/bin/bs",
      "args": ["mcp", "--mode", "discover"]
    }
  }
}
```

### `config.toml`-Schalter

Wird `bs_run` (1-tool MCP, `53` actions) ohne `--tools` gestartet, lädt `bs mcp` `enabled_tools` aus `config.toml`. Außerdem liest es `allow_local_roots` für das Tool `local`.

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
allow_local_roots = []
```

### Caching, Rate-Limits & Sicherheitsregeln

- **PageCache (`bs-mcp`):** In-Memory-LRU-Cache mit Schlüssel `(url, format, outline, prune, no_links, max_chars)`. Speichert bis zu `16` Seiten (`KEPT_PAGES`), max. `4 MiB` gesamt (`MAX_CACHE_BYTES`), mit `5 minutes` TTL (`PAGE_TTL = 300s`).
- **`fetch`-Chunking:** Liefert bis zu `40,000` Zeichen pro `fetch`-Chunk (`PAGE_CHARACTERS`). Zum Blättern `offset` übergeben.
- **Parallelität:** Auf `4` gleichzeitige Tool-Aufrufe begrenzt (`WORK_CONCURRENCY`).
- **Grenzen des HTTP-Transports (`--http`):** `POST /mcp` begrenzt Request-Bodies auf `1 MiB` (`MAX_BODY`), erzwingt einen Sliding-Window-Rate-Limiter mit `120` Anfragen pro `60` Sekunden pro Client-IP, prüft `Origin`- und `Host`-Header gegen DNS-Rebinding und verlangt auf Nicht-Loopback-Interfaces Bearer-Auth, sofern nicht explizit `--no-auth` übergeben wird.
- **Prompt-Injection-Grenze:** Übergeben Sie `--wrap-untrusted`, um externe Inhalte für das Modell klar abzugrenzen.
- **Beispiel für selbstheilenden Fehler:** Eine ungültige CDP-URL schlägt bereits vor Serverstart mit einer klaren Validierungsmeldung fehl, und ein unbekanntes Tool im Modus `discover` verweist auf `search_tools`.

### Ehrliche Grenzen ohne API-Keys

- Keine API-Keys oder externen Headless-Browser erforderlich für `search`, `fetch`, `docs`, `research`, `pkg`, `dataset`, `jobs`, `books`, `ui`, `fonts`, `colors`, `apis` und `free`.
- Geschützte Social-Quellen (wie X, LinkedIn, Instagram, TikTok oder gedrosselte Reddit-Endpoints) liefern explizite Warnungen statt stillschweigend leerer Erfolge.
- `--cdp-url` ist optional und verbindet sich nur dann mit einem bereits laufenden Browser, wenn Sie einen angeben.

### FAQ

**Mit welchem MCP-Modus sollte ich starten?**
Nutzen Sie `lean`, wenn Sie nur Websuche und -abruf bei minimalen Kontextkosten benötigen, oder `discover`, wenn alle Bereiche über zwei Router-Tools (`search_tools` und `call_tool`) erreichbar sein sollen.

**Erfordert `--http` eine Authentifizierung?**
Loopback-Bindings (`127.0.0.1`) funktionieren für lokale Clients. Für Nicht-Loopback-Bindings setzen Sie `--auth-token` (oder `BEAST_MCP_AUTH_TOKEN`); unauthentifizierte Remote-Bindings werden ohne `--no-auth` abgelehnt.

**Wie senke ich den Token-Verbrauch durch Tool-Definitionen?**
Kombinieren Sie `bs_run` (1-tool MCP, `53` actions) mit `--compact-schemas`: Dadurch bleiben `name`, `inputSchema.type`, `required`, `enum` und verschachtelte Property-Typen erhalten, während ausführliche Prosa und Annotationen entfernt werden.

## Verifizierte Schema-Stufen `v0.2.0` & Selbstheilung

| MCP-Modus | Tools | RPC-Zeichen | Tools-JSON | Gesch. Tokens | Ersparnis vs. `full` |
| --- | --- | --- | --- | --- | --- |
| **`discover`** | `2` (`search_tools`, `call_tool`) | **`1,022`** | `941` | `~235` | **`-96.3%`** |
| **`lean`** | `2` (`search`, `fetch`) | **`1,033`** | `989` | `~247` | — (unter `1,100`-Zeichen-Limit) |
| **`full --compact-schemas`** | **`39`** | **`12,952`** | `12,871` | `~3,218` | **`-49.7%`** |
| **`full`** | **`39`** | **`25,680`** | `25,599` | `~6,400` | Basiswert |

- **Spill-File-Kürzungsschutz:** Übergroße Tool-Ausgaben werden direkt gekürzt und in einer lokalen Spill-Datei gespeichert (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) — mit dem Hinweis `[Truncated — Full output saved: <path>]`.
- **Selbstheilende `ErrorEnvelope`:** Tool-Fehler liefern strukturierte Diagnosen (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`) samt `did_you_mean`, `retry_example` und `hint`, damit Agenten sich in einem Zug korrigieren können.
- **Nicht blockierender Onboarding-Hinweis:** Ist `first_run_seen == false` und `remind_after_sessions` nicht gesetzt, zeigt `mcp` einen kompakten 4-Optionen-Hinweis (Standard Lean ohne Keys, Modus/Features anpassen, optionaler Social-only-BYOK-Hinweis, später erinnern), ohne `stdio` zu blockieren oder Keys/OTPs im Chat abzufragen.

[Dokumentationsindex](../../../docs/README.md)
