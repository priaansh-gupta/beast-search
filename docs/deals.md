# Deals & Coupons (`bs deals`)

**Deals & Coupons** (`bs deals`) finds verified-source deals and official merchant offer pages across CheapShark, OzBargain RSS, DealNews RSS, first-party `/deals`/`/offers`/`/student-discount`/`/sales` URLs, and curated Reddit deal communities—with a strict **SEO coupon-farm blocklist** and explicit **`VerifiedStatus` provenance** on every item.

Back to [Docs Index](README.md) · [Shopping & Product Lookup](shop.md) · [Free Tiers & Credits](free.md) · [Communities](communities.md) · [Reddit](reddit.md)

## Part 1 — Marketing Overview

Searching for a coupon code online usually lands you on a farm of SEO spam sites pushing dead, fabricated "70% off" codes. It wastes time and erodes trust—especially when an AI agent hallucinates checkout savings from stale snippets.

`bs deals` solves that with **strict provenance and an explicit coupon-farm blocklist**. It queries transparent public deal feeds (CheapShark for PC games while preserving the required `cheapshark.com/redirect?dealID=...` attribution link, OzBargain and DealNews RSS feeds for community-reported discounts), builds direct first-party merchant offer URLs (`/deals`, `/offers`, `/student-discount`, `/sales`), and suggests relevant Reddit deal subreddits. SEO coupon farms are filtered out before results ever reach your terminal or LLM context.

Every deal carries an explicit `VerifiedStatus` (`MerchantOfficial`, `CommunityReported`, `ExpiredReported`, or `Unverified`) plus a clear `DEAL_DISCLAIMER` reminding users and agents that `bs deals` **never claims checkout validity**—always verify final price and code acceptance at merchant checkout.

**Who uses `bs deals`:**
- **PC gamers & tech buyers** tracking live CheapShark, OzBargain, and DealNews discounts with proper attribution links.
- **Students & budget shoppers** discovering first-party `/student-discount`, `/deals`, `/offers`, and `/sales` pages without wading through coupon farms.
- **AI agents** retrieving structured deal feeds with explicit provenance flags so they never over-promise an unverified discount.

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["Query, Category, Region"] --> R["Deals Router<br/>(bs deals / MCP: deals)"]
    R --> CS["CheapShark API<br/>(preserves redirect?dealID=...)"]
    R --> RSS["OzBargain & DealNews RSS<br/>(community-reported deals)"]
    R --> OFF["First-Party Offer URLs<br/>(/deals /offers /student-discount /sales)"]
    R --> SUB["Reddit Deal Subreddits<br/>(deals_subreddits)"]
    CS --> BL["Coupon-Farm Blocklist<br/>(is_blocked_coupon_farm)"]
    RSS --> BL
    OFF --> BL
    BL --> PROV["VerifiedStatus Provenance +<br/>DEAL_DISCLAIMER"]
    SUB --> PROV
    PROV --> Out["Plain Text or --json"]
```

### CLI Syntax & Flags

```text
bs deals [query] [OPTIONS]
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `[query]` | optional | Keyword, game title, store name, or brand filter. |
| `--category <cat>` | `general` | Category: `general`, `tech`, `games`, `groceries`, `travel`, `student`, or `tickets`. |
| `--region <code>` | none | Optional region hint (e.g., `us`, `au`, `uk`, `eu`, `in`). |
| `--limit <n>` | `15` | Maximum number of deal items to return. |
| `--json` | `false` | Emit structured JSON output (`DealsReport`). |

### Provenance, Attribution & Blocklist Guarantees

- **`VerifiedStatus` enum:**
  - `MerchantOfficial` — First-party merchant offer/sales/student-discount URLs.
  - `CommunityReported` — Community deal feeds such as OzBargain RSS, DealNews RSS, and CheapShark.
  - `ExpiredReported` — Deals marked expired in upstream metadata.
  - `Unverified` — Any other source whose checkout status cannot be confirmed.
- **Coupon-farm blocklist (`BLOCKED_COUPON_FARM_DOMAINS` / `is_blocked_coupon_farm`):** Strips low-trust SEO coupon farms while explicitly allowing transparent community deal aggregators (`ozbargain.com.au`, `dealnews.com`).
- **CheapShark attribution:** Always preserves the required `https://www.cheapshark.com/redirect?dealID=...` redirect URL (`CHEAPSHARK_REDIRECT_BASE`).
- **Mandatory disclaimer (`DEAL_DISCLAIMER`):** Every `DealsReport` includes an explicit disclaimer stating that `bs deals` **never claims checkout validity**.

### Examples

```bash
# Search PC game deals via CheapShark
bs deals "elden ring" --category games --limit 10 --json

# Browse tech deals with region context
bs deals "nvme ssd" --category tech --region au --limit 10

# Find official student discount and offer pages for a brand
bs deals "github" --category student --json
```

### MCP Tool

Tool name: `deals`, available in `full` (41 tools), `custom`, and `discover` (2 tools) modes.

**Request:**

```json
{
  "name": "deals",
  "arguments": {
    "query": "nvme ssd",
    "category": "tech",
    "region": "us",
    "limit": 5
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "category": "tech",
  "disclaimer": "Deals and promo links are informational only; checkout validity is never guaranteed.",
  "items": [
    {
      "title": "Example NVMe SSD Deal",
      "source": "dealnews",
      "verified_status": "CommunityReported"
    }
  ],
  "subreddits": ["r/buildapcsales", "r/deals"]
}
```

### `config.toml` Toggles (Customizability)

```toml
[features.deals]
enabled = true
```

```bash
bs config set features.deals.enabled false
```

### Rate Limits, Safety & Self-Healing `ErrorEnvelope`

- **Polite Public Feeds:** Uses standard public RSS and CheapShark JSON endpoints with zero required API keys.
- **SSRF Protection:** All outbound requests enforce SSRF validation and redirect re-validation.
- **Self-Healing `ErrorEnvelope`:** Unsupported categories emit an actionable envelope with `hint` and `retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported deals category 'cars'",
  "hint": "Use one of: general, tech, games, groceries, travel, student, tickets.",
  "retry_example": "bs deals \"laptop\" --category tech --limit 10 --json"
}
```

- **BYOK & Auth Notes:** Zero API keys, accounts, or cookies required.

### Honest Zero-Key Boundaries

- **Never claims checkout validity:** Every report carries `DEAL_DISCLAIMER` and explicit `VerifiedStatus` provenance.
- **No SEO coupon-farm stuffing:** Domains on `BLOCKED_COUPON_FARM_DOMAINS` are excluded.
- **Preserves CheapShark redirects:** Required `cheapshark.com/redirect?dealID=...` links are never stripped or rewritten.

### FAQs

**Does `bs deals` guarantee that a coupon code works at checkout?**
No. Deals expire quickly and depend on region, cart eligibility, and account status. `bs deals` reports provenance (`VerifiedStatus`) and never claims checkout validity.

**Why are OzBargain and DealNews allowed while coupon farms are blocked?**
`ozbargain.com.au` and `dealnews.com` are transparent community deal feeds with expiration signals, whereas SEO coupon farms routinely publish fabricated or expired codes.

**How does `bs deals` handle CheapShark links?**
It preserves CheapShark's required `https://www.cheapshark.com/redirect?dealID=...` redirect URL verbatim.
