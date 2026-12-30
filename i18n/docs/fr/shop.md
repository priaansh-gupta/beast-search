# Achats et recherche de produits (`bs shop`)

**Achats et recherche de produits** (`bs shop`) exécute une recherche de produits sans clé, la résolution de codes-barres GTIN/EAN/UPC, la consultation d'observations de prix participatives, la conversion de devises en temps réel, la génération déterministe de liens de comparaison vols/trains et des diagnostics WAF/CAPTCHA honnêtes pour les places de marché restreintes — le tout associé au parseur `Money` en virgule fixe Rust pur et aux extracteurs marchands structurés de `bs-extract::commerce`.

Retour à l'[Index de la documentation](../../../docs/README.md) · [Bons plans et coupons](deals.md) · [Extraction intelligente](extract.md) · [Cartes](../../../docs/maps.md) · [Visas](../../../docs/visas.md)

## Partie 1 — Présentation produit

Comparer les prix entre pays, vérifier un code-barres dans des catalogues ouverts de nutrition/produits ou savoir si une offre est réellement moins chère après frais de port et conversion de devise implique souvent de parcourir des agrégateurs saturés de publicités et de se heurter à des blocages anti-bot.

`bs shop` mise sur des **données commerciales ouvertes et vérifiables** et sur une **transparence honnête**. Plutôt que de simuler des prix extraits de géants du retail derrière des proxys résidentiels, il interroge des catalogues produits publics, des relevés de prix participatifs et des registres mondiaux de codes-barres, convertit les devises aux taux de change en direct et crée des liens de comparaison propres pour les vols et les trains. Lorsque vous ciblez une place de marché restreinte, il vous le dit franchement au lieu de renvoyer des résultats trompeurs.

Lorsqu'il lit directement des pages marchandes, Beast Search calcule les prix rendus et unitaires exacts grâce à une arithmétique monétaire sans erreur d'arrondi et classe strictement les articles neufs devant les offres reconditionnées ou d'occasion.

**À qui s'adresse `bs shop` :**
- **Consommateurs et chasseurs de bons plans** qui comparent produits, codes-barres et prix unitaires entre catalogues ouverts et devises.
- **Voyageurs** qui génèrent des liens de comparaison de vols et de trains propres sans encombrement d'affiliation.
- **Agents IA et pipelines d'automatisation** qui lisent des tarifs de boutiques structurés avec une conversion de devises fiable.

---

## Partie 2 — Référence technique

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["Requête, code-barres ou itinéraire"] --> R["Shop Router<br/>(bs shop / MCP: shop)"]
    R -->|"--kind product"| OF["Open Food / Products /<br/>Beauty / Pet Food Facts"]
    R -->|"--kind barcode"| BC["Open Facts + Open Prices +<br/>Wikidata wdt:P3962 + UPCITEMDB_KEY optionnelle"]
    R -->|"--kind flights / trains"| TR["Liens de comparaison déterministes<br/>(source_type: comparison_link)"]
    R -->|"vérification URL restreinte"| WAF["detect_gated_marketplace<br/>(blocked_waf / captcha_required)"]
    OF --> FX["Frankfurter FX<br/>(FileCache 24h, None si hors ligne)"]
    BC --> FX
    FX --> COMM["bs-extract::commerce<br/>(Money virgule fixe, JSON-LD, Shopify, Woo)"]
    TR --> Out["Texte brut ou --json"]
    WAF --> Out
    COMM --> Out
```

### Syntaxe CLI et options

```text
bs shop <query> [OPTIONS]
```

| Flag | Défaut | Objectif |
| :--- | :--- | :--- |
| `<query>` | requis | Terme de recherche produit, code-barres GTIN/EAN/UPC, URL restreinte ou itinéraire vol/train. |
| `--kind <kind>` | `product` | Mode de recherche : `product`, `barcode`, `flights` ou `trains`. |
| `--country <code>` | aucun | Filtre de code pays ISO optionnel pour les recherches produit/prix. |
| `--currency <code>` | aucun | Code devise ISO cible pour la conversion Frankfurter FX (ex. `USD`, `EUR`, `INR`, `JPY`). |
| `--limit <n>` | `10` | Nombre maximal de résultats produit ou prix à renvoyer. |
| `--json` | `false` | Émet une sortie JSON structurée (`ShopReport`). |

### Sources de données et moteur commercial Rust pur

- **Bases Open Facts (`OpenFactsDb`) :** Recherche produit et résolution de code-barres sur `Food`, `Products`, `Beauty` et `PetFood`.
- **Open Prices :** Relevés de prix réels participatifs (`OpenPriceRecord`) avec métadonnées de magasin et de lieu.
- **Wikidata GTIN (`wdt:P3962`) :** Résolution SPARQL GTIN/EAN renvoyant `WikidataGtinMatch`.
- **BYOK optionnel (`UPCITEMDB_KEY`) :** Si `UPCITEMDB_KEY` est définie dans l'environnement, `bs shop --kind barcode` interroge également UPCitemdb.
- **Frankfurter FX (`FxRates`) :** Mis en cache pendant 24 heures (`FX_CACHE_TTL`) via `FileCache` ; renvoie gracieusement `None` hors ligne.
- **Liens profonds de voyage (`ComparisonLink`) :** `--kind flights` et `--kind trains` construisent des URLs de recherche déterministes marquées `source_type: "comparison_link"` plutôt que de prétendre fournir des tarifs scrapés en direct.
- **Diagnostics des places de marché restreintes (`MarketplaceDiagnostic`) :** Détecte `amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com` et `shopping.google.com` et fournit des indications honnêtes `blocked_waf` / `captcha_required`.
- **`bs-extract::commerce` :** Rust pur, `#![forbid(unsafe_code)]`, zéro dépendance Cargo supplémentaire :
  - `Money` en virgule fixe (`amount_minor: i64`, `scale: u8`, `currency: String`) avec arithmétique entière vérifiée, conversion FX arrondie à l'éloignement de zéro et gestion des devises à 0 décimale (`JPY`, `KRW`).
  - `ShippingStatus` (`Free|Calculated|Unknown`), `ItemCondition` (`New|Refurbished|Used|Unknown`), `UnitMeasure` (`Kg|Gram|Liter|Milliliter|Count|Unknown`), `compute_landed_price` et `compute_unit_price`.
  - Extracteurs marchands structurés : `extract_json_ld_products` (gère `@graph`, `Offer`, `AggregateOffer`, `UnitPriceSpecification`, `OfferShippingDetails`), `extract_shopify_products_json` (`/products.json`, `/products/{handle}.json`) et `extract_woocommerce_products_json` (`/wp-json/wc/store/v1/products`).
  - `match_offers` (`ExactGtin`, `ExactMpn`, `TitleOverlap`, `None`) et `sort_offers_best_value` (isole strictement `New` devant `Refurbished`/`Used`/`Unknown`).

### Exemples

```bash
# Search open product catalogs with currency conversion
bs shop "oat milk" --kind product --currency USD --limit 5 --json

# Resolve a barcode across Open Facts, Open Prices, and Wikidata
bs shop 3017620422003 --kind barcode --currency EUR --json

# Generate deterministic flight or train comparison links
bs shop "NYC to LON" --kind flights --json
bs shop "LON to PAR" --kind trains --json
```

### Outil MCP

Nom de l'outil : `shop`, disponible dans les modes `full` (43 outils), `custom` et `discover` (2 outils).

**Requête :**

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

**Exemple de réponse (abrégé) :**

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

### Interrupteurs `config.toml` (Personnalisation)

```toml
[features.shop]
enabled = true
```

```bash
bs config set features.shop.enabled false
```

### Limites de débit, sécurité et `ErrorEnvelope` autoréparatrice

- **User-Agent et cache :** Envoie `beast-search/0.4.5` (`SHOP_USER_AGENT`) et met en cache les taux Frankfurter FX pendant 24 heures afin de limiter la charge amont.
- **Protection SSRF :** Toutes les requêtes sortantes appliquent la validation SSRF et la revalidation des redirections.
- **`ErrorEnvelope` autoréparatrice :** Des valeurs `--kind` invalides ou des requêtes vides produisent une enveloppe exploitable avec `hint` et `retry_example` :

```json
{
  "error": "config",
  "message": "Unsupported shop kind 'cars'",
  "hint": "Use one of: product, barcode, flights, trains.",
  "retry_example": "bs shop \"oat milk\" --kind product --limit 5 --json"
}
```

- **Notes BYOK et authentification :** Zéro clé API requise. `UPCITEMDB_KEY` est strictement optionnelle pour étendre la couverture des codes-barres.

### Limites honnêtes sans clé

- **Aucun contournement bot/CAPTCHA :** Les places de marché restreintes (`amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com`, `shopping.google.com`) ne sont jamais scrapées au-delà des WAF ou CAPTCHAs ; `bs shop` renvoie honnêtement `blocked_waf` / `captcha_required`.
- **Liens de voyage déterministes :** `--kind flights` et `--kind trains` émettent des URLs `source_type: "comparison_link"` plutôt que de faux tarifs en direct.
- **Arithmétique en virgule fixe :** L'analyse des prix et la conversion FX utilisent des entiers vérifiés `Money` plutôt que des approximations flottantes.

### FAQ

**`bs shop` scrape-t-il les prix d'Amazon ou de Walmart ?**
Non. Ces hôtes sont protégés par des WAF et CAPTCHAs stricts. `bs shop` les détecte honnêtement et se concentre sur les catalogues ouverts, Open Prices participatif, les GTIN Wikidata et les JSON structurés des boutiques.

**Ai-je besoin d'une clé API pour rechercher un code-barres ?**
Non. Open Food/Products/Beauty/Pet Food Facts, Open Prices et Wikidata `wdt:P3962` fonctionnent sans clé. La variable `UPCITEMDB_KEY` est optionnelle.

**Comment les articles reconditionnés et d'occasion sont-ils classés ?**
`sort_offers_best_value` isole strictement les offres `New` devant `Refurbished`, `Used` et `Unknown` afin qu'un article d'occasion moins cher ne se fasse jamais passer pour le meilleur prix neuf.
