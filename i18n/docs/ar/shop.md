# التسوق والبحث عن المنتجات (`bs shop`)

ينفّذ **التسوق والبحث عن المنتجات** (`bs shop`) بحثًا عن المنتجات بدون مفاتيح API، وحلّ رموز الباركود GTIN/EAN/UPC، ومراقبة الأسعار الجماعية، وتحويل العملات المباشر، وروابط مقارنة حتمية للرحلات الجوية والقطارات، وتشخيصات صادقة لجدران WAF/CAPTCHA للأسواق المحمية — مقترنًا بمحلّل `Money` ذي الفاصلة الثابتة ومستخرجات المتاجر المنظمة في `bs-extract::commerce`.

العودة إلى [فهرس التوثيق](../../../docs/README.md) · [العروض والكوبونات](deals.md) · [الاستخراج الذكي](extract.md) · [الخرائط](../../../docs/maps.md) · [التأشيرات](../../../docs/visas.md)

## الجزء 1 — نظرة عامة

عادةً ما تتطلب مقارنة الأسعار عبر الدول، أو التحقق من رمز باركود مقابل كتالوجات المنتجات والتغذية المفتوحة، أو التأكد مما إذا كان العرض أرخص فعلًا بعد الشحن وتحويل العملة، النقر عبر مجمّعات مليئة بالإعلانات ومواجهة جدران الحماية ضد الروبوتات.

يركّز `bs shop` على **بيانات التجارة المفتوحة والقابلة للتحقق** و**الإبلاغ الصادق**. فبدلًا من تزييف أسعار مسحوبة من عمالقة التجزئة المحميين خلف وكلاء سكنيين، يستعلم من كتالوجات المنتجات العامة المفتوحة، وملاحظات الأسعار الجماعية، وسجلات الباركود العالمية، ويحوّل العملات بأسعار صرف مباشرة، وينشئ روابط مقارنة نظيفة للرحلات الجوية والقطارات. وعندما توجّهه إلى سوق مقيد، يخبرك بصدق بدلًا من إعادة نتائج مضللة.

وعند قراءة صفحات المتاجر مباشرة، يحسب Beast Search الأسعار النهائية وأسعار الوحدات بدقة حسابية آمنة من أخطاء التقريب، ويبقي العناصر الجديدة متقدمة دائمًا على المجددة أو المستعملة.

**لمن هذه الأداة:**
- **المستهلكون وباحثو العروض** الذين يقارنون المنتجات والباركود وأسعار الوحدات عبر الكتالوجات المفتوحة والعملات.
- **المسافرون** الذين يولّدون روابط مقارنة نظيفة للرحلات الجوية والقطارات دون فوضى الإعلانات التابعة.
- **وكلاء الذكاء الاصطناعي وخطوط الأتمتة** الذين يقرؤون تسعير المتاجر المنظم مع تحويل دقيق للعملات.

---

## الجزء 2 — المرجع التقني

### البنية (`v0.2.0`)

```mermaid
flowchart LR
    In["استعلام أو باركود أو مسار"] --> R["موجّه التسوق<br/>(bs shop / MCP: shop)"]
    R -->|"--kind product"| OF["Open Food / Products /<br/>Beauty / Pet Food Facts"]
    R -->|"--kind barcode"| BC["Open Facts + Open Prices +<br/>Wikidata wdt:P3962 + optional UPCITEMDB_KEY"]
    R -->|"--kind flights / trains"| TR["روابط مقارنة حتمية<br/>(source_type: comparison_link)"]
    R -->|"فحص رابط مقيد"| WAF["detect_gated_marketplace<br/>(blocked_waf / captcha_required)"]
    OF --> FX["Frankfurter FX<br/>(24h FileCache, graceful None)"]
    BC --> FX
    FX --> COMM["bs-extract::commerce<br/>(Fixed-point Money, JSON-LD, Shopify, Woo)"]
    TR --> Out["نص عادي أو --json"]
    WAF --> Out
    COMM --> Out
```

### صيغة CLI والخيارات

```text
bs shop <query> [OPTIONS]
```

| الخيار | الافتراضي | الغرض |
| :--- | :--- | :--- |
| `<query>` | مطلوب | كلمة بحث منتج، باركود GTIN/EAN/UPC، رابط مقيد، أو مسار رحلة جوية/قطار. |
| `--kind <kind>` | `product` | وضع البحث: `product` أو `barcode` أو `flights` أو `trains`. |
| `--country <code>` | لا يوجد | فلتر رمز دولة ISO اختياري لعمليات البحث عن المنتجات/الأسعار. |
| `--currency <code>` | لا يوجد | رمز عملة ISO الهدف لتحويل Frankfurter FX (مثل `USD`، `EUR`، `INR`، `JPY`). |
| `--limit <n>` | `10` | الحد الأقصى لعدد نتائج المنتجات أو الأسعار. |
| `--json` | `false` | إخراج JSON منظم (`ShopReport`). |

### مصادر البيانات ومحرك التجارة بلغة Rust خالصة

- **قواعد بيانات Open Facts (`OpenFactsDb`):** بحث عن المنتجات وحلّ الباركود في `Food` و`Products` و`Beauty` و`PetFood`.
- **Open Prices:** سجلات أسعار حقيقية جماعية (`OpenPriceRecord`) مع بيانات المتجر والموقع.
- **Wikidata GTIN (`wdt:P3962`):** حلّ GTIN/EAN عبر SPARQL يُعيد `WikidataGtinMatch`.
- **BYOK اختياري (`UPCITEMDB_KEY`):** إذا تم ضبط `UPCITEMDB_KEY` في البيئة، يستعلم `bs shop --kind barcode` أيضًا من UPCitemdb.
- **Frankfurter FX (`FxRates`):** يُخزَّن مؤقتًا لمدة 24 ساعة (`FX_CACHE_TTL`) عبر `FileCache`؛ ويعيد `None` بسلاسة عند عدم الاتصال.
- **روابط السفر العميقة (`ComparisonLink`):** يبني `--kind flights` و`--kind trains` روابط بحث حتمية موسومة بـ `source_type: "comparison_link"` بدلًا من ادّعاء أسعار حية مسحوبة.
- **تشخيصات الأسواق المقيدة (`MarketplaceDiagnostic`):** يكتشف `amazon.*` و`walmart.com` و`target.com` و`ebay.*` و`flipkart.com` و`aliexpress.com` و`shopping.google.com` ويبلغ بصدق عن `blocked_waf` / `captcha_required`.
- **`bs-extract::commerce`:** Rust خالصة، `#![forbid(unsafe_code)]`، دون تبعيات Cargo إضافية:
  - نوع `Money` بالفاصلة الثابتة (`amount_minor: i64`، `scale: u8`، `currency: String`) مع حسابات صحيحة مفحوصة، وتحويل FX بالتقريب half-away-from-zero، ومعالجة عملات بدون كسور عشرية (`JPY`، `KRW`).
  - `ShippingStatus` (`Free|Calculated|Unknown`)، `ItemCondition` (`New|Refurbished|Used|Unknown`)، `UnitMeasure` (`Kg|Gram|Liter|Milliliter|Count|Unknown`)، `compute_landed_price`، و`compute_unit_price`.
  - مستخرجات المتاجر المنظمة: `extract_json_ld_products` (يتعامل مع `@graph`، `Offer`، `AggregateOffer`، `UnitPriceSpecification`، `OfferShippingDetails`)، `extract_shopify_products_json` (`/products.json`، `/products/{handle}.json`)، و`extract_woocommerce_products_json` (`/wp-json/wc/store/v1/products`).
  - `match_offers` (`ExactGtin`، `ExactMpn`، `TitleOverlap`، `None`) و`sort_offers_best_value` (يعزل العناصر `New` بصرامة قبل `Refurbished`/`Used`/`Unknown`).

### أمثلة

```bash
# البحث في كتالوجات المنتجات المفتوحة مع تحويل العملة
bs shop "oat milk" --kind product --currency USD --limit 5 --json

# حلّ باركود عبر Open Facts وOpen Prices وWikidata
bs shop 3017620422003 --kind barcode --currency EUR --json

# توليد روابط مقارنة حتمية للرحلات الجوية أو القطارات
bs shop "NYC to LON" --kind flights --json
bs shop "LON to PAR" --kind trains --json
```

### أداة MCP

اسم الأداة: `shop`، متوفرة في أوضاع `full` (43 أداة) و`custom` و`discover` (أداتان).

**الطلب:**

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

**استجابة نموذجية (مختصرة):**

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

### إعدادات `config.toml` (التخصيص)

```toml
[features.shop]
enabled = true
```

```bash
bs config set features.shop.enabled false
```

### حدود المعدل، الأمان، و`ErrorEnvelope` ذاتي الإصلاح

- **وكيل المستخدم والتخزين المؤقت:** يرسل `beast-search/0.4.5` (`SHOP_USER_AGENT`) ويخزّن أسعار صرف Frankfurter مؤقتًا لمدة 24 ساعة لتقليل الضغط على المصدر.
- **حماية SSRF:** تفرض جميع الطلبات الصادرة التحقق من SSRF وإعادة التحقق بعد إعادة التوجيه.
- **`ErrorEnvelope` ذاتي الإصلاح:** قيم `--kind` غير الصالحة أو الاستعلامات الفارغة تُصدر مغلفًا قابلًا للتنفيذ مع `hint` و`retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported shop kind 'cars'",
  "hint": "Use one of: product, barcode, flights, trains.",
  "retry_example": "bs shop \"oat milk\" --kind product --limit 5 --json"
}
```

- **ملاحظات BYOK والمصادقة:** صفر مفاتيح API مطلوبة. `UPCITEMDB_KEY` اختياري تمامًا لتوسيع تغطية الباركود.

### الحدود الصادقة بدون مفاتيح

- **لا تجاوز للروبوتات/CAPTCHA:** الأسواق المقيدة (`amazon.*`، `walmart.com`، `target.com`، `ebay.*`، `flipkart.com`، `aliexpress.com`، `shopping.google.com`) لا تُسحب أبدًا بتجاوز WAF أو CAPTCHA؛ يبلغ `bs shop` بصدق عن `blocked_waf` / `captcha_required`.
- **روابط سفر حتمية:** يصدر `--kind flights` و`--kind trains` روابط `source_type: "comparison_link"` بدلًا من أسعار حية ملفقة.
- **حساب الفاصلة الثابتة:** يستخدم تحليل الأسعار وتحويل FX حسابات `Money` صحيحة مفحوصة بدلًا من تخمينات الفاصلة العائمة.

### الأسئلة الشائعة

**هل يسحب `bs shop` أسعار Amazon أو Walmart؟**
لا. تلك المواقع محمية بجدران WAF وCAPTCHA صارمة. يكتشفها `bs shop` بصدق ويركز على الكتالوجات المفتوحة وأسعار Open Prices الجماعية ورموز GTIN من Wikidata وJSON المنظم للمتاجر.

**هل أحتاج إلى مفتاح API للبحث عن الباركود؟**
لا. قواعد Open Food/Products/Beauty/Pet Food Facts وOpen Prices وWikidata `wdt:P3962` تعمل بدون مفاتيح. تعيين `UPCITEMDB_KEY` اختياري.

**كيف تُرتَّب العناصر المجددة والمستعملة؟**
يفصل `sort_offers_best_value` القوائم الجديدة (`New`) بصرامة قبل `Refurbished` و`Used` و`Unknown` حتى لا يظهر عنصر مستعمل أرخص على أنه أقل سعر جديد.
