# Compras y Búsqueda de Productos (`bs shop`)

**Compras y Búsqueda de Productos** (`bs shop`) ejecuta búsqueda de productos sin claves, resolución de códigos de barras GTIN/EAN/UPC, observaciones de precios colaborativas, conversión de divisas FX en vivo, enlaces deterministas de comparación de vuelos/trenes y diagnósticos honestos de WAF/CAPTCHA para marketplaces restringidos — junto con el analizador `Money` de punto fijo en Rust puro y extractores estructurados de tiendas en `bs-extract::commerce`.

Volver al [Índice de Documentación](README.md) · [Ofertas y Cupones](deals.md) · [Extracción Inteligente](../../../docs/extract.md) · [Mapas](../../../docs/maps.md) · [Visas](../../../docs/visas.md)

## Parte 1 — Resumen de producto

Comparar precios entre países, verificar un código de barras contra catálogos abiertos de productos o nutrición, o comprobar si un anuncio es realmente más barato tras el envío y la conversión de divisa suele implicar hacer clic en agregadores llenos de anuncios y pelear contra muros antibots.

`bs shop` se enfoca en **datos comerciales abiertos y verificables** y en **reportes honestos**. En lugar de fingir precios extraídos de Amazon o Walmart tras proxies residenciales, consulta registros públicos abiertos (Open Food Facts, Open Products Facts, Open Beauty Facts, Open Pet Food Facts, Open Prices y Wikidata `wdt:P3962`), convierte divisas con tasas FX de Frankfurter en caché (TTL de 24 horas) y genera enlaces profundos deterministas de comparación para vuelos y trenes. Cuando apuntas a una URL de un marketplace bloqueado, te informa honestamente si el host devuelve `blocked_waf` o `captcha_required`.

Al obtener páginas de tiendas directamente (por ejemplo, tiendas Shopify o WooCommerce, o cualquier sitio que emita JSON-LD `Product`/`Offer`/`AggregateOffer`), `bs-extract::commerce` analiza precios usando aritmética entera de punto fijo `Money` (cero deriva de `f64`), calcula precios totales y unitarios (`per_100g`, `per_kg`, `per_100ml`, `per_l`, `per_count`), y separa estrictamente los artículos `New` por delante de `Refurbished`, `Used` y `Unknown`.

**Quién usa `bs shop`:**
- **Consumidores e investigadores de ofertas** que comparan productos, códigos de barras y precios unitarios en catálogos abiertos y divisas.
- **Viajeros** que generan enlaces limpios y deterministas de comparación de vuelos y trenes sin ruido de afiliados.
- **Agentes de IA y canalizaciones de automatización** que procesan JSON-LD, `/products.json` de Shopify y payloads de WooCommerce Store API con matemática entera exacta.

## Parte 2 — Referencia técnica

### Arquitectura (`v0.2.0`)

```mermaid
flowchart LR
    In["Consulta, código de barras o ruta"] --> R["Enrutador Shop<br/>(bs shop / MCP: shop)"]
    R -->|"--kind product"| OF["Open Food / Products /<br/>Beauty / Pet Food Facts"]
    R -->|"--kind barcode"| BC["Open Facts + Open Prices +<br/>Wikidata wdt:P3962 + opcional UPCITEMDB_KEY"]
    R -->|"--kind flights / trains"| TR["Enlaces de comparación deterministas<br/>(source_type: comparison_link)"]
    R -->|"revisión URL restringida"| WAF["detect_gated_marketplace<br/>(blocked_waf / captcha_required)"]
    OF --> FX["Frankfurter FX<br/>(FileCache 24h, None elegante)"]
    BC --> FX
    FX --> COMM["bs-extract::commerce<br/>(Money punto fijo, JSON-LD, Shopify, Woo)"]
    TR --> Out["Texto plano o --json"]
    WAF --> Out
    COMM --> Out
```

### Sintaxis de CLI y flags

```text
bs shop <query> [OPTIONS]
```

| Flag | Predeterminado | Propósito |
| :--- | :--- | :--- |
| `<query>` | requerido | Término de búsqueda de producto, código GTIN/EAN/UPC, URL restringida o ruta de vuelo/tren. |
| `--kind <kind>` | `product` | Modo de consulta: `product`, `barcode`, `flights` o `trains`. |
| `--country <code>` | ninguno | Código ISO de país opcional para filtrar búsquedas de producto/precio. |
| `--currency <code>` | ninguno | Código ISO de divisa destino para conversión FX con Frankfurter (p. ej., `USD`, `EUR`, `INR`, `JPY`). |
| `--limit <n>` | `10` | Número máximo de resultados de productos o precios a devolver. |
| `--json` | `false` | Emite salida JSON estructurada (`ShopReport`). |

### Fuentes de datos y motor de comercio en Rust puro

- **Bases Open Facts (`OpenFactsDb`):** búsqueda y resolución de códigos de barras en `Food`, `Products`, `Beauty` y `PetFood`.
- **Open Prices:** registros colaborativos de precios reales (`OpenPriceRecord`) con metadatos de tienda/ubicación.
- **Wikidata GTIN (`wdt:P3962`):** resolución SPARQL de GTIN/EAN que devuelve `WikidataGtinMatch`.
- **BYOK opcional (`UPCITEMDB_KEY`):** si `UPCITEMDB_KEY` está definido en el entorno, `bs shop --kind barcode` también consulta UPCitemdb.
- **Frankfurter FX (`FxRates`):** en caché por 24 horas (`FX_CACHE_TTL`) vía `FileCache`; falla elegantemente a `None` sin conexión.
- **Enlaces de viaje (`ComparisonLink`):** `--kind flights` y `--kind trains` construyen URLs de búsqueda deterministas etiquetadas con `source_type: "comparison_link"` en lugar de afirmar tarifas extraídas en vivo.
- **Diagnósticos de marketplaces restringidos (`MarketplaceDiagnostic`):** detecta `amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com` y `shopping.google.com` e informa honestamente `blocked_waf` / `captcha_required`.
- **`bs-extract::commerce`:** Rust puro, `#![forbid(unsafe_code)]`, cero dependencias adicionales de Cargo:
  - `Money` de punto fijo (`amount_minor: i64`, `scale: u8`, `currency: String`) con aritmética entera verificada, conversión FX con redondeo half-away-from-zero y manejo de divisas sin decimales (`JPY`, `KRW`).
  - `ShippingStatus` (`Free|Calculated|Unknown`), `ItemCondition` (`New|Refurbished|Used|Unknown`), `UnitMeasure` (`Kg|Gram|Liter|Milliliter|Count|Unknown`), `compute_landed_price` y `compute_unit_price`.
  - Extractores estructurados de tiendas: `extract_json_ld_products` (soporta `@graph`, `Offer`, `AggregateOffer`, `UnitPriceSpecification`, `OfferShippingDetails`), `extract_shopify_products_json` (`/products.json`, `/products/{handle}.json`) y `extract_woocommerce_products_json` (`/wp-json/wc/store/v1/products`).
  - `match_offers` (`ExactGtin`, `ExactMpn`, `TitleOverlap`, `None`) y `sort_offers_best_value` (aísla estrictamente `New` delante de `Refurbished`/`Used`/`Unknown`).

### Ejemplos

```bash
# Search open product catalogs with currency conversion
bs shop "oat milk" --kind product --currency USD --limit 5 --json

# Resolve a barcode across Open Facts, Open Prices, and Wikidata
bs shop 3017620422003 --kind barcode --currency EUR --json

# Generate deterministic flight or train comparison links
bs shop "NYC to LON" --kind flights --json
bs shop "LON to PAR" --kind trains --json
```

### Herramienta MCP

Nombre de la herramienta: `shop`, disponible en los modos `full` (41 herramientas), `custom` y `discover` (2 herramientas).

**Solicitud:**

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

**Respuesta de ejemplo (abreviada):**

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

### Interruptores de `config.toml` (personalización)

```toml
[features.shop]
enabled = true
```

```bash
bs config set features.shop.enabled false
```

### Límites de tasa, seguridad y `ErrorEnvelope` autorreparable

- **User-Agent y caché:** envía `beast-search/0.4.4` (`SHOP_USER_AGENT`) y guarda las tasas FX de Frankfurter por 24 horas para minimizar la carga en origen.
- **Protección SSRF:** todas las solicitudes salientes aplican validación SSRF y revalidación de redirecciones.
- **`ErrorEnvelope` autorreparable:** valores inválidos de `--kind` o consultas vacías emiten un envoltorio accionable con `hint` y `retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported shop kind 'cars'",
  "hint": "Use one of: product, barcode, flights, trains.",
  "retry_example": "bs shop \"oat milk\" --kind product --limit 5 --json"
}
```

- **Notas BYOK y autenticación:** cero claves API obligatorias. `UPCITEMDB_KEY` es estrictamente opcional para ampliar la cobertura de códigos de barras.

### Límites honestos sin claves

- **Sin evasión de bots/CAPTCHAs:** los marketplaces restringidos (`amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com`, `shopping.google.com`) nunca se rastrean evadiendo WAFs o CAPTCHAs; `bs shop` informa `blocked_waf` / `captcha_required` con honestidad.
- **Enlaces de viaje deterministas:** `--kind flights` y `--kind trains` emiten URLs `source_type: "comparison_link"` en lugar de tarifas en vivo inventadas.
- **Matemática de punto fijo:** el análisis de precios y la conversión FX usan matemática entera `Money` verificada en lugar de aproximaciones de punto flotante.

### Preguntas frecuentes

**¿`bs shop` extrae precios de Amazon o Walmart?**
No. Esos hosts están protegidos por WAFs y CAPTCHAs estrictos. `bs shop` los detecta con honestidad y se concentra en catálogos abiertos, Open Prices colaborativo, GTINs de Wikidata y JSON estructurado de tiendas.

**¿Necesito una clave API para consultar códigos de barras?**
No. Open Food/Products/Beauty/Pet Food Facts, Open Prices y Wikidata `wdt:P3962` son sin claves. Definir `UPCITEMDB_KEY` es opcional.

**¿Cómo se ordenan los artículos reacondicionados y usados?**
`sort_offers_best_value` aísla estrictamente los listados `New` por delante de `Refurbished`, `Used` y `Unknown`, para que un artículo usado más barato nunca aparezca como el precio nuevo más bajo.
