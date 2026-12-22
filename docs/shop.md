# Shopping & Product Lookup (`bs shop`)

**Shopping & Product Lookup** (`bs shop`) runs zero-key product search, GTIN/EAN/UPC barcode resolution, crowd-sourced price observations, live FX conversion, deterministic flight/train comparison links, and honest WAF/CAPTCHA diagnostics for gated marketplaces—paired with `bs-extract::commerce`'s pure-Rust fixed-point `Money` parser and structured merchant extractors.

Back to [Docs Index](README.md) · [Deals & Coupons](deals.md) · [Smart Extract](extract.md) · [Maps](maps.md) · [Visas](visas.md)

## Part 1 — Marketing Overview

Comparing prices across countries, verifying a barcode against open nutrition/product catalogs, or checking whether a listing is genuinely cheaper after shipping and currency conversion usually means clicking through ad-heavy aggregators and fighting bot walls.

`bs shop` focuses on **open, verifiable commerce data** and **honest reporting**. Instead of faking scraped prices from Amazon or Walmart behind residential proxies, it queries open public registries (Open Food Facts, Open Products Facts, Open Beauty Facts, Open Pet Food Facts, Open Prices, and Wikidata `wdt:P3962`), converts currencies with cached Frankfurter FX rates (24-hour TTL), and emits deterministic comparison deep links for flights and trains. When you point it at a gated marketplace URL, it tells you honestly when a host returns `blocked_waf` or `captcha_required`.

When fetching merchant pages directly (e.g., Shopify or WooCommerce storefronts, or any site emitting JSON-LD `Product`/`Offer`/`AggregateOffer`), `bs-extract::commerce` parses prices using fixed-point integer `Money` math (zero `f64` drift), calculates landed and unit prices (`per_100g`, `per_kg`, `per_100ml`, `per_l`, `per_count`), and strictly isolates `New` items ahead of `Refurbished`, `Used`, and `Unknown` listings.

**Who uses `bs shop`:**
- **Consumers & deal researchers** comparing products, barcodes, and unit prices across open catalogs and currencies.
- **Travelers** generating clean, deterministic flight and train comparison deep links without affiliate clutter.
- **AI agents & automation pipelines** parsing JSON-LD, Shopify `/products.json`, and WooCommerce Store API payloads with exact integer currency math.

## Part 2 — Technical Reference

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["Query, Barcode, or Route"] --> R["Shop Router<br/>(bs shop / MCP: shop)"]
    R -->|"--kind product"| OF["Open Food / Products /<br/>Beauty / Pet Food Facts"]
    R -->|"--kind barcode"| BC["Open Facts + Open Prices +<br/>Wikidata wdt:P3962 + optional UPCITEMDB_KEY"]
    R -->|"--kind flights / trains"| TR["Deterministic Comparison Links<br/>(source_type: comparison_link)"]
    R -->|"gated URL check"| WAF["detect_gated_marketplace<br/>(blocked_waf / captcha_required)"]
    OF --> FX["Frankfurter FX<br/>(24h FileCache, graceful None)"]
    BC --> FX
    FX --> COMM["bs-extract::commerce<br/>(Fixed-point Money, JSON-LD, Shopify, Woo)"]
    TR --> Out["Plain Text or --json"]
    WAF --> Out
    COMM --> Out
```

### CLI Syntax & Flags

```text
bs shop <query> [OPTIONS]
```

| Flag | Default | Purpose |
| :--- | :--- | :--- |
| `<query>` | required | Product search term, GTIN/EAN/UPC barcode, gated URL, or flight/train route. |
| `--kind <kind>` | `product` | Lookup mode: `product`, `barcode`, `flights`, or `trains`. |
| `--country <code>` | none | Optional ISO country code filter for product/price lookups. |
| `--currency <code>` | none | Target ISO currency code for Frankfurter FX conversion (e.g., `USD`, `EUR`, `INR`, `JPY`). |
| `--limit <n>` | `10` | Maximum number of product or price results to return. |
| `--json` | `false` | Emit structured JSON output (`ShopReport`). |

### Data Sources & Pure-Rust Commerce Engine

- **Open Facts Databases (`OpenFactsDb`):** `Food`, `Products`, `Beauty`, and `PetFood` product search and barcode resolution.
- **Open Prices:** Crowd-sourced real-world price records (`OpenPriceRecord`) with store/location metadata.
- **Wikidata GTIN (`wdt:P3962`):** SPARQL GTIN/EAN resolution returning `WikidataGtinMatch`.
- **Optional BYOK (`UPCITEMDB_KEY`):** If `UPCITEMDB_KEY` is set in the environment, `bs shop --kind barcode` also queries UPCitemdb.
- **Frankfurter FX (`FxRates`):** Cached for 24 hours (`FX_CACHE_TTL`) via `FileCache`; fails gracefully to `None` when offline.
- **Travel Deep Links (`ComparisonLink`):** `--kind flights` and `--kind trains` build deterministic search URLs tagged `source_type: "comparison_link"` rather than claiming live scraped fares.
- **Gated Marketplace Diagnostics (`MarketplaceDiagnostic`):** Detects `amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com`, and `shopping.google.com` and reports honest `blocked_waf` / `captcha_required` guidance.
- **`bs-extract::commerce`:** Pure-Rust, `#![forbid(unsafe_code)]`, zero extra Cargo dependencies:
  - Fixed-point `Money` (`amount_minor: i64`, `scale: u8`, `currency: String`) with checked integer arithmetic, half-away-from-zero FX conversion, and 0-decimal currency handling (`JPY`, `KRW`).
  - `ShippingStatus` (`Free|Calculated|Unknown`), `ItemCondition` (`New|Refurbished|Used|Unknown`), `UnitMeasure` (`Kg|Gram|Liter|Milliliter|Count|Unknown`), `compute_landed_price`, and `compute_unit_price`.
  - Structured merchant extractors: `extract_json_ld_products` (handles `@graph`, `Offer`, `AggregateOffer`, `UnitPriceSpecification`, `OfferShippingDetails`), `extract_shopify_products_json` (`/products.json`, `/products/{handle}.json`), and `extract_woocommerce_products_json` (`/wp-json/wc/store/v1/products`).
  - `match_offers` (`ExactGtin`, `ExactMpn`, `TitleOverlap`, `None`) and `sort_offers_best_value` (strictly isolates `New` ahead of `Refurbished`/`Used`/`Unknown`).

### Examples

```bash
# Search open product catalogs with currency conversion
bs shop "oat milk" --kind product --currency USD --limit 5 --json

# Resolve a barcode across Open Facts, Open Prices, and Wikidata
bs shop 3017620422003 --kind barcode --currency EUR --json

# Generate deterministic flight or train comparison links
bs shop "NYC to LON" --kind flights --json
bs shop "LON to PAR" --kind trains --json
```

### MCP Tool

Tool name: `shop`, available in `full` (41 tools), `custom`, and `discover` (2 tools) modes.

**Request:**

```json
{
  "name": "shop",
  "arguments": {
    "query": "3017620422003",
    "kind": "barcode",
    "currency": "EUR",
    "limit": 5
  }
}
```

**Sample Response (abbreviated):**

```json
{
  "query": "3017620422003",
  "kind": "barcode",
  "products": [
    {
      "barcode": "3017620422003",
      "name": "Nutella",
      "source": "open_food_facts"
    }
  ],
  "prices": [],
  "diagnostics": []
}
```

### `config.toml` Toggles (Customizability)

```toml
[features.shop]
enabled = true
```

```bash
bs config set features.shop.enabled false
```

### Rate Limits, Safety & Self-Healing `ErrorEnvelope`

- **User-Agent & Caching:** Sends `beast-search/0.2` (`SHOP_USER_AGENT`) and caches Frankfurter FX rates for 24 hours to minimize upstream load.
- **SSRF Protection:** All outbound requests enforce SSRF validation and redirect re-validation.
- **Self-Healing `ErrorEnvelope`:** Invalid `--kind` values or empty queries emit an actionable envelope with `hint` and `retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported shop kind 'cars'",
  "hint": "Use one of: product, barcode, flights, trains.",
  "retry_example": "bs shop \"oat milk\" --kind product --limit 5 --json"
}
```

- **BYOK & Auth Notes:** Zero required API keys. `UPCITEMDB_KEY` is strictly optional for expanded barcode coverage.

### Honest Zero-Key Boundaries

- **No bot/CAPTCHA bypass:** Gated marketplaces (`amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com`, `shopping.google.com`) are never scraped past WAFs or CAPTCHAs; `bs shop` reports `blocked_waf` / `captcha_required` honestly.
- **Deterministic travel links:** `--kind flights` and `--kind trains` emit `source_type: "comparison_link"` URLs rather than fabricated live fares.
- **Fixed-point math:** Price parsing and FX conversion use checked integer `Money` math rather than floating-point guesses.

### FAQs

**Does `bs shop` scrape Amazon or Walmart prices?**
No. Those hosts are gated behind strict WAFs and CAPTCHAs. `bs shop` detects them honestly and focuses on open catalogs, crowd-sourced Open Prices, Wikidata GTINs, and structured storefront JSON.

**Do I need an API key for barcode lookups?**
No. Open Food/Products/Beauty/Pet Food Facts, Open Prices, and Wikidata `wdt:P3962` are zero-key. Setting `UPCITEMDB_KEY` is optional.

**How are refurbished and used items ranked?**
`sort_offers_best_value` strictly isolates `New` listings ahead of `Refurbished`, `Used`, and `Unknown` listings so a cheaper used item never masquerades as the lowest new price.
