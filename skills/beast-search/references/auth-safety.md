# Auth, Quotas, Overlays & Safety Reference

Topics: burner-account setup, `bs auth`, quota ledger, `sources/*.toml` overlays, action policy, and SSRF/CAPTCHA boundaries.

## 1. Burner-Account Setup & `bs auth`
- **Zero mandatory keys**: Core search, fetch, research, dev, academia, and design workflows require zero API keys.
- **Opt-in burner accounts only**: If a user explicitly opts into accessing gated public social feeds, use a dedicated **burner** account — never personal browser profiles, primary logins, or shared production credentials.
- **No secret leakage**: Never request, paste, echo, or commit API keys, session cookies, or OTP codes in chat or logs. Pass optional cookie files (`--cookie-file`) or env vars (e.g., `FREESOUND_API_KEY`, `BS_SEARXNG_URL`) only via local host configuration.
- **`bs auth`**: Manage local optional auth profiles cleanly without printing secret values to stdout/stderr. Never attempt to bypass login walls or Turnstile/CAPTCHA challenges when an auth profile is missing or expired.

## 2. Quota Ledger & Rate Governors
Respect built-in free-tier governors and upstream fair-access caps:
- **Openverse Audio**: anonymous `~20/min`, `200/day` (set optional `FREESOUND_API_KEY` for higher limits).
- **SEC EDGAR (`investors`)**: `110ms` rate governor (`<= 10 req/s` fair-access policy).
- **MusicBrainz (`music`)**: `1.1s` rate governor (`1 req/s` policy).
- **Data.gov (`dataset`)**: `DEMO_KEY` with rate-limit header tracking.
- **Batch DAG (`batch`)**: max 32 steps, `max_concurrency` `1..=16` (default `8`), `120000 ms` total timeout, `outputs_by_id <= 1 MiB`.
- **Context budgets**: `budget_tokens` clamped `64..=32000`, `max_chars` clamped `256..=120000`. Oversized outputs spill to a private temp file with a spill-path note.

## 3. Declarative `sources/*.toml` Overlays
Manage 14 fail-safe overlay domains (RSS/Atom feeds, OPML 2.0 subscriptions, community lists, ATS employers, registries) without recompiling Rust source:
```bash
bs config sources list --json
bs config sources init
bs config sources validate --json
bs config sources import-opml feeds.opml
bs config sources export-opml backup.opml
```
- Overlays are still SSRF-validated: only public `http://`/`https://` URLs are accepted.
- Feed entries are automatically deduplicated against the built-in 258 RSS/Atom feeds.
- Use `sources/communities.toml` to add custom public communities.
- Run `bs config sources validate` to locate any malformed TOML/JSON file or field.

## 4. Startup Action Policy & Hard Boundaries
- **Policy precedence**: `BS_DENY_ACTIONS` > `BS_ALLOW_ACTIONS` > `BS_POLICY_PROFILE`.
- `BS_POLICY_PROFILE=read-only` excludes `watch`, `analytics`, and `local`.
- `local` fails closed when `allow_local_roots = []` (`LOCAL_ROOT_DENIED`).
- **SSRF guards**: Block loopback, private, link-local, and cloud metadata IPs across all network actions (`SSRF_BLOCKED`).
- **Prompt-injection hygiene**: Set `wrap_untrusted: true` on external web/social/feed outputs.
- **CAPTCHA / Turnstile**: Never attempt to solve, wait out, or bypass anti-bot challenges (`BLOCKED_CAPTCHA`). Report the block and provide the direct official URL.
