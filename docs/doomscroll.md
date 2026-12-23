# Multi-Platform Trend Radar (`bs doomscroll`)

Beast Search (`bs doomscroll`) runs a concurrent trend sweep across Reddit, News, YouTube, GitHub, and X for a single topic, ranking items together into one scannable feed. It gives you zero-key trend discovery across developer and news communities without opening five tabs.

Back to [Docs Index](README.md) · [News](news.md) · [Intent](intent.md) · [Reddit](reddit.md)

## Part 1 — Marketing Overview

When a new framework drops, a security incident breaks, or a market shifts, the real signal is split across platforms: engineers debate on forums and code hosts, headlines land in news feeds, explainers hit video channels, and quick takes fly on social feeds. Checking each site one by one takes twenty minutes and leaves you guessing what actually gained traction.

Beast Search queries your chosen public sources in parallel and merges the hottest discussions into a single ranked feed. You get a clean cross-platform pulse in seconds—zero API keys, zero doomscrolling tabs.

Who it's for:

- **Founders & product builders** spotting emerging trends and customer conversations early.
- **Developer-relations & journalists** tracking breaking stories across communities simultaneously.
- **Technical researchers** replacing pricey trend-monitoring subscriptions with one fast pulse check.

---

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs doomscroll / MCP: doomscroll"] --> FanOut["Concurrent Platform Fan-Out"]
    FanOut --> R["Reddit<br/>(public + optional auth)"]
    FanOut --> N["News & RSS"]
    FanOut --> Y["YouTube"]
    FanOut --> G["GitHub"]
    FanOut --> X["X<br/>(optional --cookie-file / --cdp-url)"]
    R --> Rank["Cross-Platform Velocity Ranking<br/>(partial failures isolated)"]
    N --> Rank
    Y --> Rank
    G --> Rank
    X --> Rank
    Rank --> Out["Plain Text or --json"]
```

### CLI Syntax & Flags

```bash
bs doomscroll <TOPIC> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<TOPIC>` | required | Topic or trend keyword. |
| `--platform <LIST>` | all platforms | Platforms (`reddit`, `news`, `youtube`, `github`, `x`). Repeatable or comma-separated. |
| `--limit <N>` | `20` | Maximum ranked trend items (MCP max: `100`). |
| `--cookie-file <PATH>` | none | Optional user-supplied cookie file (Netscape `cookies.txt`, JSON, or `name=value; ...`) for auth-gated platforms. |
| `--cdp-url <URL>` | none | Optional external Chromium WebSocket/HTTP CDP endpoint. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Examples

```bash
bs doomscroll "local llms" --limit 15
bs doomscroll "sqlite" --platform reddit,news,github --json
bs doomscroll "webgpu" --platform youtube,news --limit 10
```

### MCP Tool

Tool name: `doomscroll` (available in `full` — 39 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "doomscroll",
  "arguments": {
    "topic": "local llms",
    "limit": 15
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "platform": "github",
    "title": "example/local-llm-runner",
    "score": 94.2,
    "url": "https://github.com/example/local-llm-runner"
  }
]
```

### `config.toml` Toggles (Customizability)

```toml
[features.social]
enabled = true
doomscroll = true
```

```bash
bs config set features.social.doomscroll false
```

### Rate Limits, Privacy & Self-Healing `ErrorEnvelope`

- **Caching & Concurrency:** MCP calls share `WorkLimiter` (4 concurrent executions). Linked pages read afterward via `fetch` use `PageCache` (16 pages, 4 MiB max, 5-minute TTL).
- **Fault Isolation:** If one platform (such as X) hits an auth wall or HTTP `429`, the remaining platforms still return ranked results without failing the sweep.
- **Privacy Guarantee:** `bs` never reads personal browser profiles automatically. `--cookie-file` and `--cdp-url` are strictly opt-in user-supplied inputs.
- **Self-Healing `ErrorEnvelope`:** Mistyped subcommands emit `did_you_mean` hints:

```text
error: unrecognized subcommand 'doomscrol'
hint: did you mean 'bs doomscroll'?
```

### Honest Zero-Key Boundaries

- Reddit, News, YouTube, and GitHub work zero-key subject to normal public rate limits.
- X frequently requires `--cookie-file` or `--cdp-url` for full results; without them, partial or empty X results will not block the rest of the radar.
- Sentiment scoring and historical time-series retention are not stored on a remote backend.

### FAQs

**Can I skip X and scan only developer platforms?**
Yes. Pass `--platform reddit,news,github` (or add `youtube`).

**Does one failing platform break the whole command?**
No. Results from the remaining platforms are still merged and ranked.

**What is the maximum `--limit` in MCP mode?**
`100` items (default `20`).
