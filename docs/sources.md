# Custom Source Overlays & OPML 2.0 (`sources/`)

Beast Search supports **14 fail-safe `sources/` overlays** and **OPML 2.0** feed imports so teams, researchers, and enterprises can extend built-in registries without modifying Rust source code or recompiling the binary.

## Part 1: Overview

Every team tracks its own internal docs, regional job boards, niche research repos, and curated RSS feeds. Hard-coding those lists into a binary forces forks, rebuilds, and painful merge conflicts whenever a feed URL moves.

Beast Search lets you layer declarative, fail-safe source overlays and standard feed lists on top of built-in registries. Built-in catalogs stay untouched by default. If one entry is malformed or offline, Beast Search logs a clear warning and skips it instead of crashing your command.

The repo ships **`13` TOML files** under `sources/` (including `weather.toml` and `pack_manifest.toml`) plus **`10` bundled `ruzstd` Tier-A data packs** (`636,640` bytes compressed, well under the `15 MiB` cap). You can also register your own **BYO custom sources** in `custom.toml` with optional scoped credentials stored via `bs auth` under `source:<id>`.

**Who uses custom source overlays:**
- **Research teams** adding domain-specific repositories, feeds, and internal documentation portals.
- **Indie developers** curating custom job boards, datasets, and niche news lists without forking the project.
- **Security-conscious enterprises** keeping source configuration strictly local, declarative, and auditable with zero API keys.

---

## Part 2: Technical Reference

### Architecture Diagram

```mermaid
flowchart LR
    BUILTIN["Built-in Registries (14 domains)"] --> MERGE["Fail-Safe Overlay Loader"]
    OV["User sources/ Overlays (TOML / JSON)"] --> VAL["Schema & URL Validator"]
    OPML["OPML 2.0 Feeds (.opml / .xml)"] --> VAL
    VAL -- "Invalid / unreachable" --> WARN["Diagnostic warning (skipped safely)"]
    VAL -- "Valid public http(s)" --> SSRF["bs-core SSRF guard + DNS pinning"]
    SSRF --> MERGE
    MERGE --> DEDUP["Deduplicate against built-in entries"]
    DEDUP --> RT["bs CLI & MCP Tools (news, jobs, search, ...)"]
```

### How Fail-Safe Overlays Work

1. **Non-destructive layering:** Built-in catalogs stay intact by default. Drop overlay files into your `sources/` directory to add custom feeds, directories, endpoints, or entries on top of the embedded registry.
2. **Fail-safe validation:** Malformed or unreachable overlay entries emit clear diagnostics and are skipped instead of crashing the command or poisoning healthy built-in results.
3. **SSRF & boundary protection:** Every remote URL loaded from an overlay or OPML file still passes through `bs-core`'s SSRF validator, DNS pinning, and redirect re-validation (`MAX_REDIRECTS = 5`).

---

## The 14 Overlay Domains

Beast Search defines fail-safe overlay support across 14 source categories:

1. **Search engines**: custom meta-search / SearXNG endpoints
2. **News feeds**: custom RSS/Atom feeds and OPML 2.0 subscriptions
3. **Job boards & ATS employers**: custom ATS slugs and regional boards
4. **Academic papers**: custom preprint and scholarly endpoints
5. **Open-access books**: custom library and repository sources
6. **Datasets**: custom open-data catalogs
7. **Public APIs**: custom API directory entries
8. **Free tiers & startup credits**: custom credits, perks, and quotas
9. **Startup launch & funding directories**: custom launch sites, grants, and funding trackers
10. **Academia & exams**: custom university, syllabus, and exam portals
11. **Developer docs**: custom `/llms.txt` and documentation roots
12. **Media libraries**: custom open-media sources
13. **Maps & places**: custom place-discovery presets
14. **OSINT / Handle signatures**: custom handle-check and tech-fingerprint rules

---

## OPML 2.0 Support

Import standard **OPML 2.0** subscription files (`.opml` / `.xml`) to merge RSS and Atom feeds into `bs news`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<opml version="2.0">
  <head>
    <title>Custom Research Feeds</title>
  </head>
  <body>
    <outline text="AI Engineering" title="AI Engineering">
      <outline type="rss" text="Example Lab Blog" title="Example Lab Blog"
               xmlUrl="https://example.com/feed.xml" htmlUrl="https://example.com/" />
    </outline>
  </body>
</opml>
```

- Only `http://` and `https://` `xmlUrl` targets pointing to public IPs are accepted.
- Invalid or unreachable feeds are skipped with warnings so healthy feeds continue to return results.
- Duplicate feed URLs are deduplicated automatically against the built-in 258 verified RSS/Atom feeds.

## CLI Management (`bs sources` & `bs config sources`)

Manage BYO custom sources in `custom.toml`, verify Tier-A packs, and sync Tier-B runtime packs with `bs sources`:

```bash
bs sources add my-api --domain custom --query-url "https://api.example.com/search?q={query}&limit={limit}"
bs sources list --json
bs sources test my-api --query "rust" --limit 5 --json
bs sources remove my-api --json
bs sources verify --json
bs sources sync --dry-run --json
```

If a BYO custom source needs authentication, store a scoped credential using `bs auth set source:<id>` (for example `bs auth set source:my-api --from-env MY_API_TOKEN --accept-tos`).

You can also inspect and import overlay catalogs and OPML 2.0 feed lists with `bs config sources`:

```bash
bs config sources list
bs config sources init
bs config sources validate
bs config sources import-opml feeds.opml
bs config sources export-opml backup.opml
```

The `communities` overlay (`communities.toml` / `communities.json` with a `[[communities]]` array) is loaded fail-safely by [`bs communities`](communities.md). Weather endpoints live in `sources/weather.toml`.

---

### Zero-Key & Safety Boundaries

- No overlay is required: all core Beast Search commands work out of the box with zero configuration.
- Overlay files are strictly local data. Beast Search never executes arbitrary code from overlay configs or OPML documents.
- Optional authenticated feeds or BYOK keys remain strictly opt-in via environment variables or host-native masked plugin fields.

### Self-Healing Error Envelope

When an overlay file contains invalid TOML/JSON or a non-public URL, `bs config sources validate` or `bs sources` emits a nested `ErrorEnvelope` pointing to the offending file and field:

```json
{
  "error": {
    "code": "INVALID_ARGS",
    "message": "Overlay URL must use public http:// or https:// and pass SSRF checks.",
    "hint": "Remove private or loopback URLs, or run `bs config sources init` for a valid template.",
    "retryable": false,
    "retry_example": "bs config sources validate"
  }
}
```

### FAQs

**Do I need to recompile `bs` to add custom RSS feeds or job boards?**
No. Use `bs config sources import-opml feeds.opml` or add entries under `sources/` and validate with `bs config sources validate`.

**What happens if one feed inside an imported OPML file is dead or malformed?**
Beast Search skips the bad entry with a warning while all healthy built-in and custom feeds continue returning results.

Back to [Docs Index](README.md) · [Configuration](config.md) · [News](news.md) · [Jobs](jobs.md).
