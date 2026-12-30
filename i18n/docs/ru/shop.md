# Покупки и поиск товаров (`bs shop`)

**Покупки и поиск товаров** (`bs shop`) выполняет поиск товаров без API-ключей, распознавание штрихкодов GTIN/EAN/UPC, сбор краудсорсинговых цен, конвертацию валют в реальном времени, генерацию детерминированных ссылок сравнения авиабилетов и поездов, а также честную диагностику WAF/CAPTCHA для закрытых маркетплейсов — в паре с парсером `Money` с фиксированной точкой и структурированными экстракторами магазинов в `bs-extract::commerce`.

Назад к [индексу документации](../../../docs/README.md) · [Скидки и купоны](deals.md) · [Умное извлечение](extract.md) · [Карты](../../../docs/maps.md) · [Визы](../../../docs/visas.md)

## Часть 1 — Обзор возможностей

Сравнение цен в разных странах, проверка штрихкода по открытым каталогам товаров и питания или оценка реальной выгоды с учётом доставки и курса валют обычно превращаются в прокликивание рекламных агрегаторов и борьбу с бот-защитой.

`bs shop` делает ставку на **открытые проверяемые данные о товарах** и **честные отчёты**. Вместо имитации парсинга закрытых гигантов через резидентские прокси он обращается к открытым каталогам, краудсорсинговым наблюдениям цен и глобальным реестрам штрихкодов, пересчитывает валюты по актуальным курсам и формирует чистые ссылки сравнения для перелётов и поездов. Если вы указываете закрытый маркетплейс, инструмент прямо сообщает об ограничении вместо ввода в заблуждение.

При прямом чтении страниц магазинов Beast Search рассчитывает итоговую цену и цену за единицу с точной арифметикой без ошибок округления и всегда держит новые товары выше восстановленных или б/у.

**Кому подходит `bs shop`:**
- **Покупателям и аналитикам цен**, сравнивающим товары, штрихкоды и цены за единицу в открытых каталогах и разных валютах.
- **Путешественникам**, получающим чистые ссылки сравнения авиарейсов и поездов без партнёрского шума.
- **ИИ-агентам и автоматизациям**, читающим структурированные цены магазинов с точной конвертацией валют.

---

## Часть 2 — Техническая документация

### Архитектура (`v0.2.0`)

```mermaid
flowchart LR
    In["Запрос, штрихкод или маршрут"] --> R["Маршрутизатор покупок<br/>(bs shop / MCP: shop)"]
    R -->|"--kind product"| OF["Open Food / Products /<br/>Beauty / Pet Food Facts"]
    R -->|"--kind barcode"| BC["Open Facts + Open Prices +<br/>Wikidata wdt:P3962 + optional UPCITEMDB_KEY"]
    R -->|"--kind flights / trains"| TR["Детерминированные ссылки сравнения<br/>(source_type: comparison_link)"]
    R -->|"проверка закрытого URL"| WAF["detect_gated_marketplace<br/>(blocked_waf / captcha_required)"]
    OF --> FX["Frankfurter FX<br/>(24h FileCache, graceful None)"]
    BC --> FX
    FX --> COMM["bs-extract::commerce<br/>(Fixed-point Money, JSON-LD, Shopify, Woo)"]
    TR --> Out["Обычный текст или --json"]
    WAF --> Out
    COMM --> Out
```

### Синтаксис CLI и флаги

```text
bs shop <query> [OPTIONS]
```

| Флаг | По умолчанию | Назначение |
| :--- | :--- | :--- |
| `<query>` | обязательно | Поисковый запрос, штрихкод GTIN/EAN/UPC, закрытый URL или маршрут перелёта/поезда. |
| `--kind <kind>` | `product` | Режим поиска: `product`, `barcode`, `flights` или `trains`. |
| `--country <code>` | нет | Необязательный код страны ISO для фильтрации товаров/цен. |
| `--currency <code>` | нет | Целевой код валюты ISO для конвертации Frankfurter FX (например, `USD`, `EUR`, `INR`, `JPY`). |
| `--limit <n>` | `10` | Максимальное количество результатов по товарам или ценам. |
| `--json` | `false` | Вывод структурированного JSON (`ShopReport`). |

### Источники данных и движок коммерции на чистом Rust

- **Базы Open Facts (`OpenFactsDb`):** поиск товаров и распознавание штрихкодов в `Food`, `Products`, `Beauty` и `PetFood`.
- **Open Prices:** краудсорсинговые записи реальных цен (`OpenPriceRecord`) с метаданными магазина и локации.
- **Wikidata GTIN (`wdt:P3962`):** SPARQL-разрешение GTIN/EAN с возвратом `WikidataGtinMatch`.
- **Опциональный BYOK (`UPCITEMDB_KEY`):** если в окружении задан `UPCITEMDB_KEY`, `bs shop --kind barcode` дополнительно опрашивает UPCitemdb.
- **Frankfurter FX (`FxRates`):** кэшируется на 24 часа (`FX_CACHE_TTL`) через `FileCache`; при отсутствии сети безопасно возвращает `None`.
- **Ссылки сравнения путешествий (`ComparisonLink`):** `--kind flights` и `--kind trains` строят детерминированные URL поиска с меткой `source_type: "comparison_link"`, не выдавая их за спарсенные живые тарифы.
- **Диагностика закрытых маркетплейсов (`MarketplaceDiagnostic`):** распознаёт `amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com` и `shopping.google.com` и честно сообщает `blocked_waf` / `captcha_required`.
- **`bs-extract::commerce`:** чистый Rust, `#![forbid(unsafe_code)]`, без дополнительных зависимостей Cargo:
  - `Money` с фиксированной точкой (`amount_minor: i64`, `scale: u8`, `currency: String`), проверяемая целочисленная арифметика, округление FX half-away-from-zero и поддержка валют без копеек (`JPY`, `KRW`).
  - `ShippingStatus` (`Free|Calculated|Unknown`), `ItemCondition` (`New|Refurbished|Used|Unknown`), `UnitMeasure` (`Kg|Gram|Liter|Milliliter|Count|Unknown`), `compute_landed_price` и `compute_unit_price`.
  - Структурированные экстракторы: `extract_json_ld_products` (`@graph`, `Offer`, `AggregateOffer`, `UnitPriceSpecification`, `OfferShippingDetails`), `extract_shopify_products_json` (`/products.json`, `/products/{handle}.json`) и `extract_woocommerce_products_json` (`/wp-json/wc/store/v1/products`).
  - `match_offers` (`ExactGtin`, `ExactMpn`, `TitleOverlap`, `None`) и `sort_offers_best_value` (строго размещает `New` впереди `Refurbished`/`Used`/`Unknown`).

### Примеры

```bash
# Поиск в открытых каталогах с конвертацией валют
bs shop "oat milk" --kind product --currency USD --limit 5 --json

# Распознавание штрихкода через Open Facts, Open Prices и Wikidata
bs shop 3017620422003 --kind barcode --currency EUR --json

# Детерминированные ссылки сравнения авиарейсов и поездов
bs shop "NYC to LON" --kind flights --json
bs shop "LON to PAR" --kind trains --json
```

### Инструмент MCP

Имя инструмента: `shop` (доступен в режимах `full` — 43 инструмента, `custom` и `discover` — 2 инструмента).

**Запрос:**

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

**Пример ответа (сокращённо):**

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

### Настройки `config.toml`

```toml
[features.shop]
enabled = true
```

```bash
bs config set features.shop.enabled false
```

### Лимиты запросов, безопасность и `ErrorEnvelope`

- **User-Agent и кэш:** отправляет `beast-search/0.4.5` (`SHOP_USER_AGENT`) и кэширует курсы Frankfurter на 24 часа.
- **Защита SSRF:** все исходящие запросы проверяются на SSRF, включая повторную проверку редиректов.
- **Самовосстанавливающийся `ErrorEnvelope`:** неверный `--kind` или пустой запрос возвращают подсказку `hint` и `retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported shop kind 'cars'",
  "hint": "Use one of: product, barcode, flights, trains.",
  "retry_example": "bs shop \"oat milk\" --kind product --limit 5 --json"
}
```

- **BYOK и авторизация:** обязательных API-ключей нет. `UPCITEMDB_KEY` полностью опционален.

### Честные границы работы без ключей

- **Без обхода ботов/CAPTCHA:** закрытые маркетплейсы (`amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com`, `shopping.google.com`) никогда не скрейпятся в обход WAF/CAPTCHA; `bs shop` честно возвращает `blocked_waf` / `captcha_required`.
- **Детерминированные ссылки путешествий:** `--kind flights` и `--kind trains` возвращают URL с `source_type: "comparison_link"`, а не выдуманные живые тарифы.
- **Арифметика с фиксированной точкой:** цены и конвертация FX считаются целочисленно через `Money`, а не в float.

### Частые вопросы

**Скрейпит ли `bs shop` цены Amazon или Walmart?**
Нет. Эти площадки защищены строгими WAF и CAPTCHA. `bs shop` честно распознаёт их и работает с открытыми каталогами, краудсорсинговым Open Prices, GTIN из Wikidata и структурированным JSON магазинов.

**Нужен ли API-ключ для поиска по штрихкоду?**
Нет. Open Food/Products/Beauty/Pet Food Facts, Open Prices и Wikidata `wdt:P3962` работают без ключей. `UPCITEMDB_KEY` опционален.

**Как ранжируются восстановленные и б/у товары?**
`sort_offers_best_value` строго ставит предложения `New` выше `Refurbished`, `Used` и `Unknown`, чтобы более дешёвый б/у товар не маскировался под минимальную цену нового.
