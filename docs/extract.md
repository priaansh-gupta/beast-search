# Beast Search `extract`: HTTP Requests and Targeted File Extraction

`bs extract` sends an HTTP `get`, `post`, `put`, or `delete` request with custom headers, bodies, or cookies and saves the extracted content to a file. The output file extension (`.md`, `.txt`, `.html`, or `.json`) automatically chooses the output format.

## Part 1 — Marketing Overview

Automation workflows often need more than a plain web page read. You may need to send a custom request with a payload, attach headers or a session cookie, isolate one specific section of a page, and save the cleaned result straight to disk.

Beast Search combines flexible request handling with ultra-fast structured extraction in one tool. Instead of chaining fragile shell scripts into ad-hoc parsers, you make the request, isolate the exact content you want, and write clean formatted output directly to a file.

Who it's for:

- **Automation engineers** capturing clean snapshots and testing authorized endpoints reliably.
- **Data analysts** pulling structured content from web pages into clean files without brittle regexes.
- **CI pipelines** archiving repeatable web fixtures quickly with zero extra runtime dependencies.

---

## Part 2 — Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    REQ["Method + URL + Headers/Body/Cookies"] --> SSRF["SSRF guard (bs-core)"]
    SSRF --> HTTP["Stealth HTTP client (--impersonate)"]
    HTTP --> SEL["bs-extract (main_only / CSS / regex)"]
    SEL --> AI{"Optional local_ai sidecar?"}
    AI -- "Off (default) / absent" --> FMT["Format by extension (.md/.txt/.html/.json)"]
    AI -- "Configured" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> FMT
    FMT --> FILE["Output file on disk"]
```

### CLI Syntax & Flags

```bash
bs extract <get|post|put|delete> <URL> <OUT_FILE> \
  [-s|--css-selector <SELECTOR>] [--main-only <true|false>] \
  [-H|--header "Key: Value"] [-d|--data <BODY>] [-j|--json <JSON_BODY>] \
  [--cookies "k=v; ..."] [--impersonate <PROFILE>] [--timeout <SECS>]
```

| Flag | Default | Description |
| --- | --- | --- |
| `<METHOD>` | required | HTTP method: `get`, `post`, `put`, or `delete`. |
| `<URL>` | required | Target `http://` or `https://` URL. |
| `<OUT_FILE>` | required | Output file path. Extension (`.md`, `.txt`, `.html`, `.json`) selects format. |
| `-s`, `--css-selector <SEL>` | none | Optional CSS selector filter. |
| `--main-only <BOOL>` | `true` | Keep only dominant main/article content. |
| `-H`, `--header <HDR>` | none | Additional `"Key: Value"` request header (repeatable). |
| `-d`, `--data <STR>` | none | Request body string for `post` or `put`. |
| `-j`, `--json <JSON>` | none | JSON request body string for `post` or `put`. |
| `--cookies <STR>` | none | Cookie header string (`"name1=val1; name2=val2"`). |
| `--impersonate <PROF>` | `safari` | Browser TLS impersonation profile. |
| `--timeout <SECS>` | `30` | Request timeout in seconds. |

Note: `bs extract` uses seconds for `--timeout`, while `bs fetch` uses milliseconds.

### MCP Tool & JSON Example

In MCP (`full`, `discover`, or `custom` mode), the `extract` tool runs a GET fetch and supports CSS selector and regex matching directly in memory (returning text instead of writing a file).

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

Sample output (when using `regex`):

```text
Starter: $0/month
Pro: $19/month
```

Additional MCP `extract` parameters: `regex`, `raw`, `outline`, `no_links`, and `max_chars`.

### `config.toml` Toggles

```toml
[features.fetch]
enabled = true
extract = true
```

### Caching, Rate Limits & Self-Healing Errors

- `bs extract` and the MCP `extract` tool always execute live requests without reading from `PageCache`, because custom headers, methods, selectors, or regex patterns may vary per call.
- SSRF protection blocks requests targeting loopback, private, link-local, or cloud metadata addresses.

Example self-healing error envelope:

```json
{
  "error": "invalid URL",
  "why": "extract requires a valid http:// or https:// URL.",
  "suggestion": "Include the scheme and hostname before the output file path.",
  "example": "bs extract get https://example.com page.md"
}
```

### Extract `v2` Enhancements (`v0.4.0`)

- **PageIndex Section Tree Index:** Zero-embedding hierarchical heading/section tree index for fast LLM navigation without vector databases.
- **Boilerplate Scoring:** Deterministic content-vs-chrome heuristics inspired by `trafilatura` to drop navbars, cookie banners, and footers.
- **Markdown Table Cleanup:** Normalized column alignment and cell escaping modeled on `Jina Reader` formatting.
- **Grounded Extraction Hints:** Structured span/anchor hint metadata (`langextract`-style) for traceable quotes and facts.
- **PDF Inspection Hints:** Lightweight structure and metadata inspection hints for PDF documents (plus optional pure-Rust `--features anydoc`).

### Optional Local AI Sidecar Hooks (`Vision, OCR & Embeddings`)

For teams opting into local vision model web extraction sidecars, `bs-core` exposes pure-Rust JSON-over-stdio hooks for:

- **`compact_extract`** (extract / embed / route)
- **`ocr_mobile`** (dedicated OCR)
- **`vision_model`** (vision OCR & scene captioning at `tier = "high"`)

All hooks default to **`off`** with zero bundled model weights, zero C FFI, and zero automatic downloads. Missing or disabled sidecars emit `LocalAiOutcome::Fallback` and degrade cleanly to pure-Rust `bs-extract` / `BM25F`. See [Configuration](config.md).

### Honest Zero-Key Boundaries

`bs extract` requires no API keys for public endpoints. It does not execute client-side JavaScript frameworks to hydrate empty HTML shells, and it does not bypass login walls unless you supply your own authorized headers or cookies.

### FAQs

**How does `bs extract` decide what format to save?**
From the extension of `<OUT_FILE>`: `.md`, `.txt`, `.html`, or `.json`.

**Can I send a POST request with JSON from the CLI?**
Yes: `bs extract post https://httpbin.org/post out.json -j '{"hello":"world"}'`.

**Does the MCP `extract` tool write files to disk?**
No. The MCP tool returns extracted text directly to the caller and supports `regex` matching in addition to `css_selector`.

Back to [Docs Index](README.md).
