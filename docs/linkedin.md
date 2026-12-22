# LinkedIn Public Search (`bs linkedin`)

Beast Search (`bs linkedin`) discovers public LinkedIn profiles and posts from the CLI or MCP `social` tool. It starts with zero-key public lookups and supports optional user-supplied `--cookie-file` or `--cdp-url` fallbacks when LinkedIn displays an authentication wall.

Back to [Docs Index](README.md) · [Jobs](jobs.md) · [X](x.md) · [Instagram](insta.md)

## Part 1 — Marketing Overview

Checking a company's leadership background, a candidate's public profile, or a public announcement on LinkedIn usually hits a hard login wall after two clicks. Commercial B2B enrichment APIs fill that gap with per-credit pricing that does not fit occasional research.

`bs linkedin` provides a clean entry point for public profile and post discovery. Like the other high-friction social adapters, its `config.toml` toggle defaults to `false` so you only turn it on when you need it.

Recruiters, sales engineers, founders doing customer discovery, and analysts use `bs linkedin` for quick public lookups without installing browser extensions or buying heavy enrichment suites. For open roles specifically, prefer [`bs jobs`](jobs.md), which reads public ATS endpoints directly without login walls.

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["CLI: bs linkedin / MCP: social (platform=linkedin)"] --> Parse["Query / URL Parser"]
    Parse --> Pub["Zero-Key Public Lookup<br/>(domain-validated site: dorks)"]
    Pub --> Check{"Auth Wall?"}
    Check -- "No" --> Out["Plain Text or --json"]
    Check -- "Yes (optional BYOK)" --> Auth["--cookie-file / --cdp-url<br/>(never touches personal profiles)"]
    Auth --> Out
```

### CLI Syntax & Flags

```bash
bs linkedin <QUERY> [OPTIONS]
```

| Flag | Default | Description |
| :--- | :--- | :--- |
| `<QUERY>` | required | Search query or public LinkedIn URL. |
| `--limit <N>` | `10` | Maximum results. |
| `--cookie-file <PATH>` | none | Optional user-supplied cookie file (Netscape `cookies.txt`, JSON, or `name=value; ...`). |
| `--cdp-url <URL>` | none | Optional external Chromium WebSocket/HTTP CDP endpoint. |
| `--json` | `false` | Emit structured JSON output. |

Global flags (`--text-only`, `--max-chars`, `--budget-tokens`) also apply.

### Examples

```bash
bs linkedin "rust systems engineer berlin" --limit 5
bs linkedin "https://www.linkedin.com/company/example/" --json
```

### MCP Tool

Tool name: `social` with `platform: "linkedin"` (available in `full` — 39 tools, `custom`, and `discover` — 2 tools modes).

**Request:**

```json
{
  "name": "social",
  "arguments": {
    "platform": "linkedin",
    "query": "rust systems engineer",
    "limit": 5
  }
}
```

**Sample Output (truncated):**

```json
[
  {
    "platform": "linkedin",
    "title": "Example Engineer - Systems Lead",
    "url": "https://www.linkedin.com/in/example-engineer",
    "snippet": "Public profile snippet."
  }
]
```

### `config.toml` Toggles (Customizability)

`features.social.linkedin` defaults to `false`:

```toml
[features.social]
enabled = true
linkedin = false
```

```bash
bs config set features.social.linkedin true
```

### Privacy, BYOK, Rate Limits & Self-Healing `ErrorEnvelope`

- **Personal Profile Isolation:** `bs` **never** reads or touches your personal browser profiles automatically.
- **Host-Native Masked BYOK Fields:** Store optional tokens in host-native masked config fields (`user_config`, `userConfig`, `variables`) rather than plain text prompts.
- **Rate Limits:** LinkedIn enforces strict bot and rate protections. Keep queries infrequent and targeted.
- **Self-Healing `ErrorEnvelope`:** Typo suggestions use Damerau-Levenshtein matching, and auth walls emit explicit `auth_required` hints:

```text
error: unrecognized subcommand 'linkdin'
hint: did you mean 'bs linkedin'?
```

### Honest Zero-Key Boundaries

- Zero-key mode relies strictly on publicly indexed profiles and pages.
- Private connections, InMail, contact emails, and logged-in-only feeds are never accessible without your own authorized session.
- For open job listings, prefer `bs jobs`, which hits public ATS APIs directly without login walls.

### FAQs

**Does `bs linkedin` extract private email addresses or phone numbers?**
No. It returns only public profile/post metadata and snippets.

**What MCP tool name handles LinkedIn?**
Call `social` with `"platform": "linkedin"`.

**Why is `features.social.linkedin` disabled by default?**
Because LinkedIn frequently enforces auth walls on anonymous traffic; enabling it is opt-in.
