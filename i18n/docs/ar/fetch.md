# Beast Search `fetch`: جلب صفحات الويب بتخفٍ وتحويلها إلى Markdown

يقوم `bs fetch` بتنزيل صفحة ويب مع محاكاة TLS شبيهة بالمتصفح، ويشغّل حلّال تحديات الروبوتات QuickJS دون اتصال عند الحاجة، ثم يحوّل HTML إلى Markdown نظيف أو نص عادي أو HTML خام. يعمل محليًا في ملف تنفيذي واحد دون تثبيت Chromium بدون واجهة.

## الجزء 1 — نظرة عامة

عادةً ما تفشل قراءة صفحات الويب الحديثة باستخدام برنامج نصي بسيط. فالمواقع تعرض صفحات التحقق من الروبوتات، أو تدفن المقالات وسط فوضى التنقل، أو تجبرك على تشغيل متصفح ثقيل لمجرد قراءة بضع فقرات من التوثيق.

يجلب Beast Search محتوى Markdown نظيفًا وقابلًا للقراءة مباشرة من صفحات التوثيق والمدونات والمنتديات العامة — حيث يفاوض على الصيغ المبسطة تلقائيًا، ويزيل ضجيج قوائم التنقل، ويتعامل مع الفحوصات الشائعة بسرعة دون تشغيل متصفح سطح مكتب ثقيل أو دفع رسوم سحابية لكل صفحة.

لمن هذه الأداة:

- **الكتّاب والباحثون** الذين يحوّلون مقالات الويب المزدحمة إلى ملاحظات نظيفة وقابلة للقراءة في ثوانٍ.
- **المهندسون** الذين يسحبون التوثيق والمراجع الحديثة دون عبء أتمتة المتصفح البطيئة.
- **مساعدو الذكاء الاصطناعي** الذين يقرؤون صفحات الويب بإيجاز مع الحفاظ على مساحة نافذة السياق.

---

## الجزء 2 — المرجع التقني

### مخطط البنية

```mermaid
flowchart LR
    URL["رابط الهدف (http / https)"] --> SSRF["حماية SSRF (bs-core)"]
    SSRF --> TLS["جلب TLS متخفٍ (safari/chrome/firefox/edge)"]
    TLS --> CHK{"تحدي روبوتات؟"}
    CHK -- "نعم" --> QJS["حلّال QuickJS دون اتصال (bs-challenge)"]
    CHK -- "لا" --> EXT["bs-extract (HTML إلى md/text/html)"]
    QJS --> EXT
    EXT --> AI{"ملحق local_ai اختياري؟"}
    AI -- "متوقف (افتراضي) / غائب" --> CACHE["PageCache (16 صفحة، 4 MiB، 5 دقائق TTL)"]
    AI -- "مُعدّ" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> CACHE
    CACHE --> OUT["مخرجات مجزأة (40,000 حرف/جزء)"]
```

### صيغة CLI والخيارات

```bash
bs fetch <URL> [--format <md|text|html>] [-s|--css <SELECTOR>] \
  [--impersonate <safari|chrome|firefox|edge|random|none>] \
  [--no-fallbacks] [--no-challenges] [--timeout <MS>] \
  [--raw] [--outline] [--no-links] [--json]
```

| الخيار | الافتراضي | الوصف |
| --- | --- | --- |
| `<URL>` | مطلوب | رابط الهدف `http://` أو `https://`. |
| `--format <FMT>` | `md` | صيغة المخرجات (`md`، `markdown`، `text`، أو `html`). |
| `-s`, `--css <SEL>` | لا يوجد | محدد CSS اختياري لاستخراج العناصر المطابقة. |
| `--impersonate <PROF>` | `safari` | ملف محاكاة TLS للمتصفح (`safari`، `chrome`، `firefox`، `edge`، `random`، `none`). |
| `--no-fallbacks` | `false` | تعطيل وكلاء المستخدم البديلين لمعاينة الروابط عند الحظر. |
| `--no-challenges` | `false` | تعطيل حلّ تحديات الروبوتات عبر QuickJS دون اتصال. |
| `--timeout <MS>` | `30000` | مهلة الجلب الكلية بالملي ثانية. |
| `--raw` | `false` | تعطيل التفاوض على Markdown وتقليم المحتوى. |
| `--outline` | `false` | إضافة مخطط للعناوين H1-H3 مع إزاحات الأحرف في البداية. |
| `--no-links` | `false` | إزالة أهداف الروابط التشعبية مع الإبقاء على نص الرابط. |
| `--json` | `false` | إخراج JSON منظم بدلًا من النص المنسق. |

### صيغ الإدخال

- روابط HTTP/HTTPS كاملة: `bs fetch https://example.com/docs`
- استخراج موجه عبر CSS: `bs fetch https://example.com -s "article main"`
- التنقل في الصفحات الطويلة عبر MCP: مرّر `offset` من نهاية الجزء السابق لقراءة شريحة الـ `40,000` حرف التالية من الذاكرة المؤقتة دون إعادة الجلب.

### أداة MCP ومثال JSON

أداة `fetch` متوفرة في أوضاع MCP المسماة `lean` و`discover` و`full` و`custom`. في وضع `lean`، لا يُعرض سوى `url` و`offset` إلا إذا تم تعيين `--extended-params` (مما يضيف `format` و`css_selector`). في أوضاع `full` و`custom`، تُعرض أيضًا `raw` و`outline` و`no_links` و`max_chars`.

```json
{
  "name": "fetch",
  "arguments": {
    "url": "https://example.com/guide",
    "offset": 0,
    "format": "markdown",
    "outline": true
  }
}
```

مخرجات نموذجية:

```markdown
# Example Guide
Source: https://example.com/guide

## Outline
- H1 Example Guide (offset 0)
- H2 Installation (offset 142)

## Installation
Install the single binary and run `bs --help`.
```

### إعدادات `config.toml`

```toml
[features.fetch]
enabled = true            # Enable bs fetch
extract = true            # Enable bs extract
map = true                # Enable bs map
crawl = true              # Enable bs crawl
offline_challenges = true # Enable offline QuickJS challenge solving
```

### التخزين المؤقت، حدود المعدل، والأخطاء ذاتية الإصلاح

- تخزّن أداة MCP `fetch` الصفحات المستخرجة في ذاكرة LRU مؤقتة محدودة بالحجم في الذاكرة (`KEPT_PAGES = 16`، `MAX_CACHE_BYTES = 4 MiB`، `PAGE_TTL = 5 minutes`).
- تشمل مفاتيح التخزين المؤقت `url` و`format` و`outline` و`prune` و`no_links` و`max_chars`. الطلبات التي تحتوي على `css_selector` تتجاوز الذاكرة المؤقتة.
- تُعاد الاستجابات في أجزاء تصل إلى `40,000` حرف (`PAGE_CHARACTERS = 40_000`) مع مؤشر `offset` للمتابعة.
- التنفيذ المتزامن لأدوات MCP محدود بـ 4 استدعاءات متزامنة (`WORK_CONCURRENCY = 4`).

مثال على مغلّف الخطأ ذاتي الإصلاح (`--json`):

```json
{
  "error": "unsupported --impersonate 'opera'",
  "why": "The requested TLS impersonation profile is not recognized.",
  "suggestion": "Choose one of: safari, chrome, firefox, edge, random, none.",
  "example": "bs fetch https://example.com --impersonate chrome"
}
```

### خطافات ملحق الذكاء الاصطناعي المحلي الاختيارية (`Vision, OCR & Embeddings`)

يحتوي `bs-core` على خطافات ملحقة بلغة Rust خالصة وبدون C FFI (`local_ai`) لسير عمل **Vision, OCR & Embeddings** الاختياري:

- **`compact_extract`** — تقطيع متدرج للطبقات (`low`: 2–4 طبقات، `medium`: 10–16 طبقة، `high`: 20 طبقة) للاستخراج والتضمينات الكثيفة والتوجيه.
- **`ocr_mobile`** — حزمة ONNX OCR للأجهزة المحمولة (أو OCR سريع/صغير في `low`).
- **`vision_model`** — OCR بصري ووصف للمشاهد (مفعّل في `high`).

الذكاء الاصطناعي المحلي يكون افتراضيًا على `tier = "off"` مع **صفر أوزان نماذج مدمجة** و**صفر تنزيلات تلقائية** و**صفر C FFI**. إذا كان معطلًا أو غائبًا، يعيد Beast Search القيمة `LocalAiOutcome::Fallback` ويستمر بسلاسة على خط المعالجة `bs-extract` / `BM25F`. راجع [الإعدادات](../../../docs/config.md) لمفاتيح التهيئة.

### الحدود الصادقة بدون مفاتيح

لا يشغّل `bs fetch` تطبيقات الصفحة الواحدة الكاملة في محرك متصفح حقيقي، ولا يتجاوز تحديات CAPTCHA التفاعلية أو صفحات تسجيل الدخول المدفوعة. عندما يتطلب موقع ما بيئة DOM كاملة أو جلسة دخول، مرّر نقطة نهاية CDP خارجية اختيارية في MCP (`bs mcp --cdp-url ws://...`) أو صدّر ملفات تعريف الارتباط صراحةً حيثما يكون مدعومًا.

### الأسئلة الشائعة

**هل يثبّت `bs fetch` متصفح Chromium أو Playwright؟**
لا. يستخدم محاكاة TLS أصلية بلغة Rust وحلّال تحديات QuickJS مدمجًا يعمل دون اتصال.

**كيف أقرأ صفحة ويب طويلة جدًا في MCP دون استنزاف السياق؟**
استدعِ `fetch` بالقيمة `offset: 0`. كل استجابة محددة بـ 40,000 حرف وتعطيك `offset` التالي للقراءة من ذاكرة LRU المؤقتة التي تدوم 5 دقائق.

**ما الذي يغيّره `--raw`؟**
يتخطى التفاوض على محتوى Markdown وتقليم المحتوى الاستدلالي، ويعيد مخرجات الاستخراج غير المقلمة.

العودة إلى [فهرس التوثيق](../../../docs/README.md).
