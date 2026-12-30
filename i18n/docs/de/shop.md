# Einkaufen & Produktsuche (`bs shop`)

**Einkaufen & Produktsuche** (`bs shop`) führt eine Produktsuche ohne API-Keys, GTIN/EAN/UPC-Barcode-Auflösung, Community-Preisbeobachtungen, Live-Währungsumrechnung, deterministische Flug-/Zug-Vergleichslinks sowie ehrliche WAF-/CAPTCHA-Diagnosen für geschützte Marktplätze aus — kombiniert mit dem reinen Rust-Festkomma-`Money`-Parser und strukturierten Shop-Extraktoren aus `bs-extract::commerce`.

Zurück zum [Dokumentationsindex](../../../docs/README.md) · [Angebote & Gutscheine](deals.md) · [Smarte Extraktion](extract.md) · [Karten](../../../docs/maps.md) · [Visa](../../../docs/visas.md)

## Teil 1 — Produktüberblick

Preise länderübergreifend zu vergleichen, einen Barcode in offenen Nährwert-/Produktkatalogen zu prüfen oder herauszufinden, ob ein Angebot nach Versand und Währungsumrechnung wirklich günstiger ist, bedeutet meist, sich durch werbelastige Preisvergleiche und Bot-Sperren zu kämpfen.

`bs shop` setzt auf **offene, überprüfbare Handelsdaten** und **ehrliche Ausgaben**. Statt gescrapte Preise von geschützten Handelsriesen über Wohn-Proxys vorzutäuschen, fragt es öffentliche Produktkataloge, Crowd-Preisdatenbanken und weltweite Barcode-Register ab, rechnet Währungen mit Live-Kursen um und erzeugt saubere Vergleichslinks für Flüge und Züge. Bei eingeschränkten Marktplätzen weist es ehrlich darauf hin, statt irreführende Ergebnisse zu liefern.

Beim direkten Lesen von Shop-Seiten berechnet Beast Search exakte End- und Grundpreise mit rundungssicherer Währungsarithmetik und reiht Neuware konsequent vor generalüberholten oder gebrauchten Angeboten ein.

**Für wen `bs shop` gedacht ist:**
- **Verbraucher & Schnäppchenjäger**, die Produkte, Barcodes und Grundpreise über offene Kataloge und Währungen vergleichen.
- **Reisende**, die saubere Flug- und Zug-Vergleichslinks ohne Affiliate-Ballast erzeugen.
- **KI-Agenten & Automatisierungen**, die strukturierte Shop-Preise mit präziser Währungsumrechnung lesen.

---

## Teil 2 — Technische Referenz

### Architektur (`v0.2.0`)

```mermaid
flowchart LR
    In["Anfrage, Barcode oder Route"] --> R["Shop Router<br/>(bs shop / MCP: shop)"]
    R -->|"--kind product"| OF["Open Food / Products /<br/>Beauty / Pet Food Facts"]
    R -->|"--kind barcode"| BC["Open Facts + Open Prices +<br/>Wikidata wdt:P3962 + optionales UPCITEMDB_KEY"]
    R -->|"--kind flights / trains"| TR["Deterministische Vergleichslinks<br/>(source_type: comparison_link)"]
    R -->|"Gated-URL-Prüfung"| WAF["detect_gated_marketplace<br/>(blocked_waf / captcha_required)"]
    OF --> FX["Frankfurter FX<br/>(24h FileCache, graceful None)"]
    BC --> FX
    FX --> COMM["bs-extract::commerce<br/>(Festkomma-Money, JSON-LD, Shopify, Woo)"]
    TR --> Out["Klartext oder --json"]
    WAF --> Out
    COMM --> Out
```

### CLI-Syntax & Flags

```text
bs shop <query> [OPTIONS]
```

| Flag | Standard | Zweck |
| :--- | :--- | :--- |
| `<query>` | erforderlich | Produktsuchbegriff, GTIN/EAN/UPC-Barcode, geschützte URL oder Flug-/Zugroute. |
| `--kind <kind>` | `product` | Suchmodus: `product`, `barcode`, `flights` oder `trains`. |
| `--country <code>` | keiner | Optionaler ISO-Ländercode-Filter für Produkt-/Preissuchen. |
| `--currency <code>` | keiner | Ziel-ISO-Währungscode für die Frankfurter-FX-Umrechnung (z. B. `USD`, `EUR`, `INR`, `JPY`). |
| `--limit <n>` | `10` | Maximale Anzahl zurückgegebener Produkt- oder Preisergebnisse. |
| `--json` | `false` | Strukturierte JSON-Ausgabe (`ShopReport`). |

### Datenquellen & reine Rust-Commerce-Engine

- **Open-Facts-Datenbanken (`OpenFactsDb`):** Produktsuche und Barcode-Auflösung über `Food`, `Products`, `Beauty` und `PetFood`.
- **Open Prices:** Crowd-gesourcte reale Preisbeobachtungen (`OpenPriceRecord`) mit Store-/Standort-Metadaten.
- **Wikidata GTIN (`wdt:P3962`):** SPARQL-GTIN/EAN-Auflösung mit Rückgabe von `WikidataGtinMatch`.
- **Optionales BYOK (`UPCITEMDB_KEY`):** Ist `UPCITEMDB_KEY` in der Umgebung gesetzt, fragt `bs shop --kind barcode` zusätzlich UPCitemdb ab.
- **Frankfurter FX (`FxRates`):** Über `FileCache` für 24 Stunden (`FX_CACHE_TTL`) zwischengespeichert; fällt offline sauber auf `None` zurück.
- **Reise-Deeplinks (`ComparisonLink`):** `--kind flights` und `--kind trains` erzeugen deterministische Such-URLs mit `source_type: "comparison_link"`, statt Live-Tarife vorzugeben.
- **Diagnose geschützter Marktplätze (`MarketplaceDiagnostic`):** Erkennt `amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com` sowie `shopping.google.com` und meldet ehrlich `blocked_waf` / `captcha_required`.
- **`bs-extract::commerce`:** Reines Rust, `#![forbid(unsafe_code)]`, null zusätzliche Cargo-Abhängigkeiten:
  - Festkomma-`Money` (`amount_minor: i64`, `scale: u8`, `currency: String`) mit geprüfter Ganzzahlarithmetik, Half-away-from-zero-FX-Umrechnung und Unterstützung für 0-Dezimal-Währungen (`JPY`, `KRW`).
  - `ShippingStatus` (`Free|Calculated|Unknown`), `ItemCondition` (`New|Refurbished|Used|Unknown`), `UnitMeasure` (`Kg|Gram|Liter|Milliliter|Count|Unknown`), `compute_landed_price` und `compute_unit_price`.
  - Strukturierte Shop-Extraktoren: `extract_json_ld_products` (unterstützt `@graph`, `Offer`, `AggregateOffer`, `UnitPriceSpecification`, `OfferShippingDetails`), `extract_shopify_products_json` (`/products.json`, `/products/{handle}.json`) und `extract_woocommerce_products_json` (`/wp-json/wc/store/v1/products`).
  - `match_offers` (`ExactGtin`, `ExactMpn`, `TitleOverlap`, `None`) und `sort_offers_best_value` (trennt `New` strikt vor `Refurbished`/`Used`/`Unknown`).

### Beispiele

```bash
# Search open product catalogs with currency conversion
bs shop "oat milk" --kind product --currency USD --limit 5 --json

# Resolve a barcode across Open Facts, Open Prices, and Wikidata
bs shop 3017620422003 --kind barcode --currency EUR --json

# Generate deterministic flight or train comparison links
bs shop "NYC to LON" --kind flights --json
bs shop "LON to PAR" --kind trains --json
```

### MCP-Tool

Tool-Name: `shop`, verfügbar in den Modi `full` (43 Tools), `custom` und `discover` (2 Tools).

**Anfrage:**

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

**Beispielantwort (gekürzt):**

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

### `config.toml`-Schalter (Anpassbarkeit)

```toml
[features.shop]
enabled = true
```

```bash
bs config set features.shop.enabled false
```

### Rate-Limits, Sicherheit & selbstheilende `ErrorEnvelope`

- **User-Agent & Caching:** Sendet `beast-search/0.4.5` (`SHOP_USER_AGENT`) und cached Frankfurter-FX-Kurse 24 Stunden lang, um Upstream-Last zu minimieren.
- **SSRF-Schutz:** Alle ausgehenden Anfragen erzwingen SSRF-Prüfung und Redirect-Neuvalidierung.
- **Selbstheilende `ErrorEnvelope`:** Ungültige `--kind`-Werte oder leere Anfragen liefern eine verwertbare Fehlerhülle mit `hint` und `retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported shop kind 'cars'",
  "hint": "Use one of: product, barcode, flights, trains.",
  "retry_example": "bs shop \"oat milk\" --kind product --limit 5 --json"
}
```

- **BYOK- & Auth-Hinweise:** Keine API-Keys erforderlich. `UPCITEMDB_KEY` ist strikt optional für erweiterte Barcode-Abdeckung.

### Ehrliche Grenzen ohne API-Keys

- **Kein Bot-/CAPTCHA-Bypass:** Geschützte Marktplätze (`amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com`, `shopping.google.com`) werden niemals an WAFs oder CAPTCHAs vorbei gescrapt; `bs shop` meldet ehrlich `blocked_waf` / `captcha_required`.
- **Deterministische Reiselinks:** `--kind flights` und `--kind trains` liefern URLs mit `source_type: "comparison_link"` statt erfundener Live-Tarife.
- **Festkomma-Arithmetik:** Preis-Parsing und FX-Umrechnung nutzen geprüfte Ganzzahl-`Money`-Mathematik statt Gleitkomma-Näherungen.

### Häufige Fragen (FAQ)

**Scrapt `bs shop` Preise von Amazon oder Walmart?**
Nein. Diese Hosts sind durch strenge WAFs und CAPTCHAs geschützt. `bs shop` erkennt sie ehrlich und konzentriert sich auf offene Kataloge, Open Prices, Wikidata-GTINs und strukturiertes Shop-JSON.

**Brauche ich einen API-Key für Barcode-Abfragen?**
Nein. Open Food/Products/Beauty/Pet Food Facts, Open Prices und Wikidata `wdt:P3962` funktionieren ohne Key. `UPCITEMDB_KEY` ist optional.

**Wie werden generalüberholte und gebrauchte Artikel sortiert?**
`sort_offers_best_value` reiht `New`-Angebote strikt vor `Refurbished`, `Used` und `Unknown` ein, sodass ein günstigerer Gebrauchtartikel nie als bester Neupreis erscheint.
