# Legal Open-Access Book Search (`bs books`)

Beast Search (`bs books`) searches legal open-access, public-domain, and library metadata across Open Library, Internet Archive, DOAB, OpenStax, Gutendex, and Google Books, with legal OA `--extract` and `--download` workflows. It never queries piracy sites or shadow libraries.

Back to [Docs Index](README.md) · [Papers](papers.md) · [Universities & Scholarships](academia.md)

## Part 1 — Marketing Overview

Finding a legitimately free textbook, classic novel, or peer-reviewed monograph online means bouncing between separate catalogs with completely different search filters. Worse, general search engines routinely bury open-access editions beneath broken links or unauthorized mirrors.

Beast Search pulls strictly from six legal, established catalogs in one pass—combining peer-reviewed college textbooks, open-access academic books, public-domain classics, library archives, and bibliographic metadata. You can locate citable editions and save lawful open-access texts directly for reading or study.

Who it's for:

- **Students & educators** discovering free, peer-reviewed textbooks and public-domain course readings.
- **Librarians & researchers** verifying bibliographic details and open-access availability across major catalogs.
- **Builders & reading-list curators** sourcing lawful texts without paying for redundant API wrappers.

---

## Part 2 — Technical Reference

### Architecture

```mermaid
flowchart LR
    CLI["CLI: bs books / MCP: books"] --> FanOut["Concurrent Catalog Fan-Out"]
    FanOut --> OL["Open Library"]
    FanOut --> IA["Internet Archive (public domain)"]
    FanOut --> DOAB["DOAB (Open Access)"]
    FanOut --> OS["OpenStax / LibreTexts"]
    FanOut --> GX["Gutendex (Project Gutenberg)"]
    FanOut --> GB["Google Books Metadata"]
    OL --> Filter["Legal Open-Access Filter"]
    IA --> Filter
    DOAB --> Filter
    OS --> Filter
    GX --> Filter
    GB --> Filter
    Filter --> OA{"--extract / --download?"}
    OA -->|"Yes (legal OA/PD only)"| DL["SSRF-Safe Bounded Fetch"]
    OA -->|"No"| Out["Plain Text or --json Output"]
    DL --> Out
```

### CLI Syntax & Flags

```bash
bs books <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Book title, author, topic, or ISBN query. |
| `--source <LIST>` | all sources | Filter sources (`openlibrary`, `archive`, `doab`, `openstax`, `gutendex`, `google`). Repeatable or comma-separated. |
| `--open-access-only <BOOL>` | `true` | Restrict to open-access records when supported (`true` or `false`). |
| `--extract` | `false` | Extract readable text from legal open-access or public-domain books. |
| `--download <DIR>` | none | Download strictly legal open-access or public-domain files into `<DIR>`. |
| `--limit <N>` | `20` | Maximum results to return. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`, `--wrap-untrusted`) also apply.

### Examples

```bash
bs books "linear algebra" --source openstax,doab --limit 10
bs books "pride and prejudice" --source gutendex --json
bs books "linear algebra done right" --download ./books/
bs books "9780262033848" --open-access-only false
```

### MCP Tool

Tool name: `books` (available in `full`, `custom`, and `discover` modes; part of the **39-tool** `full` catalog).

**Request:**

```json
{
  "name": "books",
  "arguments": {
    "query": "introduction to algorithms",
    "sources": ["openlibrary", "doab", "openstax"],
    "limit": 10
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "title": "Introduction to Linear Algebra",
    "authors": ["OpenStax"],
    "source": "openstax",
    "open_access": true,
    "url": "https://openstax.org/details/books/calculus-volume-1"
  }
]
```

### `config.toml` Toggles

```toml
[features.research]
enabled = true
books = true
```

Update from the CLI:

```bash
bs config set features.research.books false
```

### Caching, Rate Limits & Self-Healing Errors

- **Caching & Concurrency:** MCP executions share `WorkLimiter` (4 concurrent calls). Fetched catalog pages use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits:** Public book APIs apply polite rate limits. If one catalog is slow or temporarily unavailable, the remaining catalogs still return results.
- **Self-Healing Errors:** Running `bs book "calculus"` returns an `ErrorEnvelope`:

```json
{
  "error": "unrecognized subcommand 'book'",
  "did_you_mean": "books",
  "retry_example": "bs books \"calculus\" --source openstax --limit 5",
  "hint": "Use bs books for legal open-access book search."
}
```

### Legal Open-Access & Safety Guarantees

- **Legal Sources Only:** `bs books` strictly searches open-access, public-domain, and library metadata sources. It never queries piracy sites, torrent indexes, or shadow libraries.
- Google Books results without an API key provide public bibliographic metadata and preview links, not full copyrighted text.
- Every download URL passes through SSRF validation, DNS pinning, redirect re-validation, and bounded response limits.

### FAQs

**Does `bs books` download pirated ebooks?**
No. It queries only legal open-access, public-domain, and library metadata catalogs (Open Library, Internet Archive, DOAB, OpenStax/LibreTexts, Gutendex, and Google Books).

**Can I look up a book by ISBN?**
Yes. Pass the ISBN-10 or ISBN-13 directly as the query string.

[Docs Index](README.md)
