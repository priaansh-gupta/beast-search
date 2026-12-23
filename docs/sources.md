# Custom Source Overlays & OPML 2.0 (`sources/`)

Beast Search supports **14 fail-safe `sources/` overlays** and **OPML 2.0** feed imports so teams, researchers, and enterprises can extend built-in registries without modifying Rust source code or recompiling the binary.

## Part 1 — Marketing Overview

Every organization tracks its own internal docs, regional job boards, niche academic repositories, and curated RSS feeds. Hard-coding those lists into a binary forces forks, rebuilds, and painful merge conflicts whenever a single feed URL moves.

Beast Search supports declarative, fail-safe source overlays and standard feed list imports. Built-in catalogs stay untouched by default; simply layer your own custom lists on top. If a single entry is malformed or offline, Beast Search logs a clear warning and skips it instead of crashing your workflow.

**Who uses custom source overlays:**
- **Research teams** adding domain-specific repositories, feeds, and internal documentation portals.
- **Indie developers** curating custom job boards, datasets, and niche news lists without forking the project.
- **Security-conscious enterprises** keeping source configuration strictly local, declarative, and auditable with zero API keys.

---

## Part 2 — Technical Reference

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

1. **Search engines** — custom meta-search / SearXNG endpoints
2. **News feeds** — custom RSS/Atom feeds and OPML 2.0 subscriptions
3. **Job boards & ATS employers** — custom ATS slugs and regional boards
4. **Academic papers** — custom preprint and scholarly endpoints
5. **Open-access books** — custom library and repository sources
6. **Datasets** — custom open-data catalogs
7. **Public APIs** — custom API directory entries
8. **Free tiers & startup credits** — custom credits, perks, and quotas
9. **Startup launch & funding directories** — custom launch sites, grants, and funding trackers
10. **Academia & exams** — custom university, syllabus, and exam portals
11. **Developer docs** — custom `/llms.txt` and documentation roots
12. **Media libraries** — custom open-media sources
13. **Maps & places** — custom place-discovery presets
14. **OSINT / Handle signatures** — custom handle-check and tech-fingerprint rules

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

## CLI Management (`bs config sources`)

```bash
bs config sources list
bs config sources init
bs config sources validate
bs config sources import-opml feeds.opml
bs config sources export-opml backup.opml
```

The `communities` overlay (`communities.toml` / `communities.json` with a `[[communities]]` array) is loaded fail-safely by [`bs communities`](communities.md).

---

### Zero-Key & Safety Boundaries

- No overlay is required: all core Beast Search commands work out of the box with zero configuration.
- Overlay files are strictly local data — Beast Search never executes arbitrary code from overlay configs or OPML documents.
- Optional authenticated feeds or BYOK keys remain strictly opt-in via environment variables or host-native masked plugin fields.

### Self-Healing Error Envelope

When an overlay file contains invalid TOML/JSON or a non-public URL, `bs config sources validate` emits an actionable diagnostic pointing to the offending file and field:

```json
{
  "error": "invalid overlay entry",
  "why": "Overlay URL must use public http:// or https:// and pass SSRF checks.",
  "suggestion": "Remove private/loopback URLs or run `bs config sources init` for a valid template.",
  "example": "bs config sources validate"
}
```

### FAQs

**Do I need to recompile `bs` to add custom RSS feeds or job boards?**
No. Use `bs config sources import-opml feeds.opml` or add entries under `sources/` and validate with `bs config sources validate`.

**What happens if one feed inside an imported OPML file is dead or malformed?**
Beast Search skips the bad entry with a warning while all healthy built-in and custom feeds continue returning results.

Back to [Docs Index](README.md) · [Configuration](config.md) · [News](news.md) · [Jobs](jobs.md).
