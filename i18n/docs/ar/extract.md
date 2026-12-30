# Beast Search `extract`: طلبات HTTP والاستخراج الموجّه إلى ملف

يرسل `bs extract` طلب HTTP بصيغة `get` أو `post` أو `put` أو `delete` مع ترويسات أو محتوى أو ملفات تعريف ارتباط مخصصة، ويحفظ المحتوى المستخرج في ملف. يحدد امتداد ملف المخرجات (`.md` أو `.txt` أو `.html` أو `.json`) صيغة المخرجات تلقائيًا.

## الجزء 1 — نظرة عامة

غالبًا ما تحتاج تدفقات الأتمتة إلى أكثر من مجرد قراءة صفحة ويب عادية. فقد تحتاج إلى إرسال طلب مخصص مع بيانات، أو إرفاق ترويسات أو ملف تعريف ارتباط للجلسة، أو عزل قسم محدد من الصفحة، ثم حفظ النتيجة النظيفة مباشرة على القرص.

يجمع Beast Search بين مرونة التعامل مع الطلبات وسرعة الاستخراج المنظم في أداة واحدة. بدلًا من ربط برامج نصية هشة بمحللات مؤقتة، تُنفّذ الطلب، وتعزل المحتوى الذي تريده بالضبط، وتكتب مخرجات منسقة نظيفة مباشرة في ملف.

لمن هذه الأداة:

- **مهندسو الأتمتة** الذين يلتقطون لقطات نظيفة ويختبرون نقاط النهاية المصرح بها بموثوقية.
- **محللو البيانات** الذين يسحبون محتوى منظمًا من صفحات الويب إلى ملفات نظيفة دون تعبيرات نمطية هشة.
- **خطوط CI** التي تؤرشف بيانات ويب متكررة بسرعة ودون تبعيات تشغيل إضافية.

---

## الجزء 2 — المرجع التقني

### مخطط البنية

```mermaid
flowchart LR
    REQ["الطريقة + الرابط + الترويسات/المحتوى/الكوكيز"] --> SSRF["حماية SSRF (bs-core)"]
    SSRF --> HTTP["عميل HTTP متخفٍ (--impersonate)"]
    HTTP --> SEL["bs-extract (main_only / CSS / regex)"]
    SEL --> AI{"ملحق local_ai اختياري؟"}
    AI -- "متوقف (افتراضي) / غائب" --> FMT["التنسيق حسب الامتداد (.md/.txt/.html/.json)"]
    AI -- "مُعدّ" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> FMT
    FMT --> FILE["ملف المخرجات على القرص"]
```

### صيغة CLI والخيارات

```bash
bs extract <get|post|put|delete> <URL> <OUT_FILE> \
  [-s|--css-selector <SELECTOR>] [--main-only <true|false>] \
  [-H|--header "Key: Value"] [-d|--data <BODY>] [-j|--json <JSON_BODY>] \
  [--cookies "k=v; ..."] [--impersonate <PROFILE>] [--timeout <SECS>]
```

| الخيار | الافتراضي | الوصف |
| --- | --- | --- |
| `<METHOD>` | مطلوب | طريقة HTTP: `get` أو `post` أو `put` أو `delete`. |
| `<URL>` | مطلوب | رابط الهدف `http://` أو `https://`. |
| `<OUT_FILE>` | مطلوب | مسار ملف المخرجات. الامتداد (`.md`، `.txt`، `.html`، `.json`) يحدد الصيغة. |
| `-s`, `--css-selector <SEL>` | لا يوجد | فلتر محدد CSS اختياري. |
| `--main-only <BOOL>` | `true` | الاحتفاظ بالمحتوى الرئيسي/المقال فقط. |
| `-H`, `--header <HDR>` | لا يوجد | ترويسة طلب إضافية `"Key: Value"` (قابلة للتكرار). |
| `-d`, `--data <STR>` | لا يوجد | نص جسم الطلب لـ `post` أو `put`. |
| `-j`, `--json <JSON>` | لا يوجد | جسم طلب JSON لـ `post` أو `put`. |
| `--cookies <STR>` | لا يوجد | ترويسة ملفات تعريف الارتباط (`"name1=val1; name2=val2"`). |
| `--impersonate <PROF>` | `safari` | ملف محاكاة TLS للمتصفح. |
| `--timeout <SECS>` | `30` | مهلة الطلب بالثواني. |

ملاحظة: يستخدم `bs extract` الثواني للخيار `--timeout`، بينما يستخدم `bs fetch` الملي ثانية.

### أداة MCP ومثال JSON

في MCP (أوضاع `full` أو `discover` أو `custom`)، تنفّذ أداة `extract` طلب GET وتدعم محدد CSS والتعبيرات النمطية مباشرة في الذاكرة (وتعيد نصًا بدلًا من كتابة ملف).

```json
{
  "name": "extract",
  "arguments": {
    "url": "https://example.com/pricing",
    "format": "markdown",
    "css_selector": "main table",
    "main_content_only": true
  }
}
```

مخرجات نموذجية (عند استخدام `regex`):

```text
Starter: $0/month
Pro: $19/month
```

معاملات MCP الإضافية لـ `extract`: `regex`، `raw`، `outline`، `no_links`، و`max_chars`.

### إعدادات `config.toml`

```toml
[features.fetch]
enabled = true
extract = true
```

### التخزين المؤقت، حدود المعدل، والأخطاء ذاتية الإصلاح

- ينفّذ كل من `bs extract` وأداة MCP `extract` طلبات مباشرة دائمًا دون القراءة من `PageCache`، لأن الترويسات المخصصة أو الطرق أو المحددات أو التعبيرات النمطية قد تختلف مع كل استدعاء.
- تحظر حماية SSRF الطلبات الموجهة إلى عناوين loopback أو الخاصة أو link-local أو البيانات الوصفية للسحابة.

مثال على مغلّف الخطأ ذاتي الإصلاح:

```json
{
  "error": "invalid URL",
  "why": "extract requires a valid http:// or https:// URL.",
  "suggestion": "Include the scheme and hostname before the output file path.",
  "example": "bs extract get https://example.com page.md"
}
```

### خطافات ملحق الذكاء الاصطناعي المحلي الاختيارية (`Vision, OCR & Embeddings`)

للفرق التي تختار استخدام ملحقات استخراج الويب البصرية المحلية، يوفّر `bs-core` خطافات JSON-over-stdio بلغة Rust خالصة لكل من:

- **`compact_extract`** (استخراج / تضمين / توجيه)
- **`ocr_mobile`** (OCR مخصص)
- **`vision_model`** (OCR بصري ووصف للمشاهد عند `tier = "high"`)

تكون جميع الخطافات افتراضيًا على **`off`** مع صفر أوزان نماذج مدمجة، وصفر C FFI، وصفر تنزيلات تلقائية. تعيد الملحقات الغائبة أو المعطلة `LocalAiOutcome::Fallback` وتتراجع بسلاسة إلى `bs-extract` / `BM25F`. راجع [الإعدادات](../../../docs/config.md).

### الحدود الصادقة بدون مفاتيح

لا يتطلب `bs extract` أي مفاتيح API لنقاط النهاية العامة. ولا يشغّل أطر عمل JavaScript على جانب العميل لملء هياكل HTML الفارغة، ولا يتجاوز جدران تسجيل الدخول ما لم تزوّده بترويساتك أو ملفات تعريف ارتباطك المصرح بها.

### الأسئلة الشائعة

**كيف يقرر `bs extract` صيغة الملف المحفوظ؟**
من امتداد `<OUT_FILE>`: `.md` أو `.txt` أو `.html` أو `.json`.

**هل يمكنني إرسال طلب POST بصيغة JSON من سطر الأوامر؟**
نعم: `bs extract post https://httpbin.org/post out.json -j '{"hello":"world"}'`.

**هل تكتب أداة MCP `extract` ملفات على القرص؟**
لا. تعيد أداة MCP النص المستخرج مباشرة إلى المستدعي وتدعم مطابقة `regex` إضافة إلى `css_selector`.

العودة إلى [فهرس التوثيق](../../../docs/README.md).
