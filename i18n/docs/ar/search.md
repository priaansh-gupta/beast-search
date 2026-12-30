# Beast Search `search` و `search-batch`: بحث ويب شامل بدون مفاتيح API

ينفّذ `bs search` استعلام بحث شامل متزامن عبر محركات البحث العامة، ويعيد عناوين وروابط ومقتطفات مُزالة التكرار دون الحاجة إلى أي مفتاح API. أما `bs search-batch` فينفّذ ما يصل إلى خمسة استعلامات بالتتابع ويعيد نتائج مُزالة التكرار لكل استعلام في أمر واحد.

## الجزء 1 — نظرة عامة

عادةً ما يتطلب العثور على روابط ويب موثوقة من سطر الأوامر أو داخل مساعد ذكاء اصطناعي التسجيل للحصول على مفتاح API مدفوع، ومتابعة الحصص الشهرية، وتدوير بيانات الاعتماد. وعندما يقيّد محرك واحد الطلبات أو يعيد نتائج ضعيفة، تتعطل البرامج النصية وتتوقف تدفقات عمل الوكلاء.

`bs search` أداة بحث ويب مفتوحة المصدر مصممة للعمل بدون أي مفاتيح API في ملف تنفيذي واحد سريع. تطرح سؤالك مرة واحدة، فيستعلم Beast Search من عدة محركات عامة بالتزامن، ويدمج الروابط المتكررة، ويعيد نصًا نظيفًا أو مخرجات منظمة بدقة عالية وزمن استجابة منخفض.

**لمن هذه الأداة:**
- **المطورون** الذين يتحققون من التوثيق الحديث وملاحظات الإصدار ومراجع المكتبات مباشرة من الطرفية.
- **الباحثون والمحللون** الذين يستكشفون زوايا متعددة بسرعة باستخدام البحث الدفعي دون التنقل بين علامات تبويب المتصفح.
- **وكلاء الذكاء الاصطناعي والأتمتة** الذين يبنون إجاباتهم على روابط ويب حديثة ومُزالة التكرار دون حصص API مدفوعة.

---

## الجزء 2 — المرجع التقني

### مخطط البنية

```mermaid
flowchart LR
    Q["استعلام / استعلامات (1..=5)"] --> CLI["bs search / search-batch"]
    Q --> MCP["أداة MCP: search / search_batch"]
    CLI --> ENG["MetaSearchEngine (محركات متزامنة)"]
    MCP --> ENG
    ENG --> COOLDOWN["فترة تهدئة وحماية إعادة المحاولة لكل محرك"]
    COOLDOWN --> DEDUP["إزالة التكرار وترتيب RRF"]
    DEDUP --> FMT["نص (مقتطفات 500 حرف) أو JSON"]
```

### صيغة CLI والخيارات

`bs search`:

```bash
bs search <QUERY> [--limit <1..=20>] [--json]
```

| الخيار | الافتراضي | الوصف |
| --- | --- | --- |
| `<QUERY>` | مطلوب | نص استعلام البحث. |
| `--limit <N>` | `8` | الحد الأقصى لعدد النتائج (`1..=20`). |
| `--json` | `false` | إخراج JSON منظم بدلًا من النص العادي. |

`bs search-batch`:

```bash
bs search-batch <QUERY_1> [QUERY_2 ... QUERY_5] [--limit <1..=20>] [--json]
```

| الخيار | الافتراضي | الوصف |
| --- | --- | --- |
| `<QUERIES>` | مطلوب | من استعلام واحد إلى خمسة استعلامات (`1..=5`). |
| `--limit <N>` | `8` | الحد الأقصى لعدد النتائج لكل استعلام (`1..=20`). |
| `--json` | `false` | إخراج JSON منظم بدلًا من النص العادي. |

تنطبق خيارات الضغط العامة (`--text-only`، `--max-chars`، `--budget-tokens`) أيضًا على المخرجات النصية.

### صيغ الإدخال

- كلمات مفتاحية قياسية: `bs search "tokio select cancel safety"`
- تحديد النطاق بصيغة البحث القياسية: `bs search "async trait site:docs.rs"`
- معامل `scope` في MCP: عندما يبدو `scope` كاسم مضيف (مثل `docs.rs`)، يضيف Beast Search تلقائيًا `site:docs.rs` إلى الاستعلام.
- تُرفض صيغة bang غير المدعومة (`!!`) مبكرًا مع رسالة خطأ واضحة بدلًا من إرسال استعلامات معطلة إلى المصدر.

### أدوات MCP وأمثلة JSON

أداة `search` مفعّلة في جميع أوضاع MCP (`lean`، `discover`، `full`، `custom`). أما `search_batch` فتتوفر في وضع `full` و`discover` أو عند إدراجها في وضع `custom`.

استدعاء `search`:

```json
{
  "name": "search",
  "arguments": {
    "query": "rust clap derive subcommand",
    "limit": 5,
    "scope": "docs.rs"
  }
}
```

مخرجات نموذجية (نص عادي تُعيده أداة MCP):

```text
1. clap - Rust
   https://docs.rs/clap/latest/clap/
   A simple to use, efficient, and full-featured Command Line Argument Parser.

2. Subcommand in clap - Rust
   https://docs.rs/clap/latest/clap/trait.Subcommand.html
   Parse a sub-command into a user-defined enum.
```

استدعاء `search_batch`:

```json
{
  "name": "search_batch",
  "arguments": {
    "queries": ["rust serde_json value", "rust toml crate docs"],
    "limit": 5
  }
}
```

### إعدادات `config.toml`

```toml
[features.search]
enabled = true      # Enable bs search
batch = true        # Enable bs search-batch
safe_search = false # Prefer safe-search filtering when supported by engines
```

التحديث عبر CLI:

```bash
bs config set features.search.safe_search true
```

### التخزين المؤقت، حدود المعدل، والأخطاء ذاتية الإصلاح

- استعلامات البحث محدودة بـ `1..=20` نتيجة (`DEFAULT_LIMIT = 8`، `MAX_LIMIT = 20`)، ويقبل `search_batch` بحد أقصى `5` استعلامات في الاستدعاء الواحد (`MAX_BATCH_QUERIES = 5`).
- تُضغط المقتطفات وتُقتطع إلى `500` حرف (`MAX_SNIPPET = 500`) لإبقاء المخرجات متوقعة لنوافذ سياق الذكاء الاصطناعي.
- إذا فشل أحد المحركات الخارجية، تستمر المحركات الأخرى؛ وإذا لم يعد أي محرك بنتائج، يوضح Beast Search أي المحركات فشلت وسبب ذلك.

مثال على مغلّف الخطأ ذاتي الإصلاح (`--json`):

```json
{
  "error": "empty search query",
  "why": "search requires a non-empty query string.",
  "suggestion": "Pass a keyword or phrase after `bs search`.",
  "example": "bs search \"rust async runtime\" --limit 5"
}
```

### الحدود الصادقة بدون مفاتيح

لأن `bs search` يستعلم من نقاط نهاية عامة بدون مفاتيح API، قد تقيّد بعض المحركات عناوين IP المشتركة أحيانًا أو تعيد صفر نتائج للاستعلامات شديدة التقييد. استخدم `bs search-batch` باعتدال (حتى 5 استعلامات) واجمع بينه وبين `bs fetch` لقراءة الصفحات الموثوقة مباشرة.

### الأسئلة الشائعة

**هل يحتاج `bs search` إلى مفتاح API من Google أو Bing أو Brave؟**
لا. فهو يستعلم من محركات عامة بالتزامن بدون أي مفاتيح API أو خطوات تسجيل.

**كم عدد الاستعلامات التي يمكنني تشغيلها في `bs search-batch`؟**
حتى 5 استعلامات لكل أمر، مع إعادة 1 إلى 20 نتيجة لكل استعلام.

**كيف أحصر النتائج في موقع ويب واحد؟**
استخدم `site:example.com` في استعلام CLI، أو مرّر `"scope": "example.com"` في أداة MCP المسماة `search`.

العودة إلى [فهرس التوثيق](../../../docs/README.md).
