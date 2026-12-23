# Reddit Search & Thread Extraction (`bs reddit`)

Beast Search (`bs reddit`) searches Reddit posts, extracts full threads with nested comment trees, and fetches recent user submissions or comments via Arctic Shift and PullPush. It works without a Reddit API key for public content, with optional OAuth, cookie-file, or CDP fallbacks when Reddit tightens anonymous access.

Back to [Docs Index](README.md) · [Communities](communities.md) · [Intent](intent.md) · [Doomscroll](doomscroll.md)

## Part 1 — Marketing Overview

Real engineering feedback, troubleshooting fixes, and candid product reviews often live inside long Reddit comment trees. Reading them through a browser means fighting pop-ups, login nags, and aggressive rate limits, while commercial API access prices out casual scripts and small tools.

`bs reddit` gives you direct access to search posts, read full comment discussions, jump straight to the top matching thread for a topic, and check a username's public history through open archives.

**Who uses `bs reddit`:**
- **Product managers** validating real user pain points and candid product reviews.
- **Developers** finding real-world troubleshooting tips and bug workarounds inside nested discussions.
- **AI agents & researchers** summarizing community consensus without manual browsing or pricey social-listening plans.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs reddit / MCP: reddit"] --> Mode{"Mode Dispatch"}
    Mode --> Search["Search / Subreddit Query"]
    Mode --> Thread["Thread / Post Tree<br/>(--thread / --post)"]
    Mode --> User["User History<br/>(Arctic Shift / PullPush)"]
    Search --> Fetch["Zero-Key Public Endpoint<br/>(+ optional --oauth-token /<br/>--cookie-file / --cdp-url)"]
    Thread --> Fetch
    Fetch --> Out["Plain Text or --json<br/>(warnings[] on auth_required)"]
    User --> Out
```

### CLI Syntax & Flags

```bash
bs reddit <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Search query, username (with `--user-*`), or Reddit thread URL/permalink (with `--thread`). |
| `-r`, `--subreddit <NAME>` | none | Subreddit filter (without `r/`). |
| `--thread` | `false` | Fetch full thread and nested comment tree instead of searching. |
| `--post` | `false` | Fetch a single post and top comments (auto-resolves keyword to top thread). |
| `--user-posts` | `false` | Fetch recent submissions by a Reddit username (via Arctic Shift). |
| `--user-comments` | `false` | Fetch recent comments by a Reddit username (via Arctic Shift). |
| `--sort <ORDER>` | `relevance` | Sort order (`relevance`, `hot`, `new`, `top`, `comments`). |
| `--time <WINDOW>` | `all` | Time window (`hour`, `day`, `week`, `month`, `year`, `all`). |
| `--limit <N>` | `10` | Maximum posts or comments. |
| `--oauth-token <TOKEN>` | none | Optional Reddit OAuth bearer token for `oauth.reddit.com`. |
| `--cookie-file <PATH>` | none | Optional user-supplied cookie file (Netscape `cookies.txt`, JSON, or `name=value; ...`). |
| `--cdp-url <URL>` | none | Optional external Chromium WebSocket/HTTP CDP endpoint. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Examples

```bash
bs reddit "sqlite wal concurrency" -r rust --sort top --time year
bs reddit "https://www.reddit.com/r/rust/comments/abc123/example/" --thread
bs reddit "best static site generator" --post --text-only
bs reddit "spez" --user-posts --limit 5 --json
```

### MCP Tool

Tool name: `reddit` (available in `full` — 43 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "reddit",
  "arguments": {
    "action": "search",
    "query": "rust sqlite wal",
    "subreddit": "rust",
    "text_only": true,
    "limit": 8
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "title": "Tips for SQLite WAL mode in Rust",
    "subreddit": "rust",
    "score": 142,
    "num_comments": 38,
    "url": "https://www.reddit.com/r/rust/comments/abc123/tips_for_sqlite_wal/"
  }
]
```

### `config.toml` Toggles (Customizability)

```toml
[features.social]
enabled = true
reddit = true
```

```bash
bs config set features.social.reddit false
```

### Rate Limits, Privacy & Self-Healing `ErrorEnvelope`

- **Caching & Concurrency:** MCP calls share `WorkLimiter` (4 concurrent executions). Thread pages fetched via `fetch` use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Rate Limits & `auth_required`:** Reddit aggressively rate-limits unauthenticated datacenter IPs. When blocked anonymously, `bs reddit` surfaces an explicit `auth_required` warning and falls back cleanly where archive endpoints allow.
- **Privacy & BYOK:** `bs` never touches personal browser profiles. Optional tokens use host-native masked config fields (`user_config`, `userConfig`, `variables`) or explicit CLI flags.
- **Self-Healing `ErrorEnvelope`:** Mistyped subcommands emit fuzzy suggestions:

```text
error: unrecognized subcommand 'redit'
hint: did you mean 'bs reddit'?
```

### Honest Zero-Key Boundaries

- Public Reddit posts, comments, and Arctic Shift / PullPush archives work without an API key, subject to upstream rate limits and IP reputation.
- Private or quarantined subreddits require your own valid `--oauth-token` or `--cookie-file`.
- Deleted content may still appear only if indexed by public archives.

### FAQs

**Do I need a Reddit developer app for `bs reddit`?**
No for public searches and threads. `--oauth-token` is strictly optional for higher limits or private access.

**What does `--post` do differently from `--thread`?**
`--post` auto-resolves a keyword to the top matching thread and returns it with top comments, whereas `--thread` extracts the full nested comment tree for a URL or permalink.

**How does `--user-posts` work?**
It queries the public Arctic Shift archive by username without requiring a Reddit login.
