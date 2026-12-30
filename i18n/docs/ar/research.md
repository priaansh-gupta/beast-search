# Beast Search `research`: بحث معمّق متعدد الزوايا بدون LLM

ينفّذ `bs research` بحثًا معمقًا تكراريًا متعدد الزوايا عبر بحث الويب وواجهات الأوراق العلمية، ويرتّب المصادر بخوارزمية RRF مع تنوع النطاقات، ويضغط السياق باستخدام BM25، ويخرج استشهادات مدمجة `[1]..[N]` دون استدعاء أي API لنموذج لغوي.

## الجزء 1 — نظرة عامة

عادةً ما تقيّدك منتجات البحث المعمق باشتراكات شهرية أو تستهلك ميزانيات ضخمة من رموز LLM لمجرد جمع المصادر وإزالة تكرارها. وفي أغلب الأحيان لديك بالفعل مساعد قوي أو تقديرك الخاص؛ ما تحتاجه فعليًا هو حزمة أدلة مرتبة وجاهزة للاستشهاد ومجمعة من نطاقات متنوعة.

`bs research` أداة بحث معمق مفتوحة المصدر مع استشهادات وبدون مفاتيح API. توسّع سؤالك عبر عدة زوايا بحث، وتتحقق اختياريًا من الفهارس الأكاديمية المجانية، وتوازن النتائج عبر نطاقات متنوعة، وتقتطع المقاطع لتناسب ميزانية القراءة أو المساعد. يحمل كل مقتطف استشهادًا مدمجًا نظيفًا.

**لمن هذه الأداة:**
- **المهندسون وقادة التقنية** الذين يجمعون ملخصات قابلة للتحقق من عدة مصادر قبل اتخاذ قرارات معمارية.
- **المحللون والطلاب** الذين يسحبون مصادر ويب وأكاديمية متوازنة مع استشهادات جاهزة للصق.
- **وكلاء الذكاء الاصطناعي وتدفقات العمل** الذين يفصلون جمع المصادر المحلي السريع عن الصياغة النهائية دون التقيد باشتراكات مغلقة.

---

## الجزء 2 — المرجع التقني

### مخطط البنية

```mermaid
flowchart LR
    Q["استعلام البحث (العمق 1..=3)"] --> ROUTER["توسيع استعلام بدون LLM وفلتر النية/النطاق الزمني"]
    ROUTER --> WEB["البحث الشامل (bs-search)"]
    ROUTER --> ACAD["توزيع أكاديمي (arXiv, Europe PMC, OpenAlex)"]
    WEB --> RRF["RRF لتنوع النطاقات (--per-domain)"]
    ACAD --> RRF
    RRF --> BM25["ضغط المقاطع بـ BM25 (--budget-tokens)"]
    BM25 --> OUT["حزمة أدلة مع استشهادات [1]..[N]"]
```

### صيغة CLI والخيارات

```bash
bs research <QUERY> [--depth <1..=3>] [--per-domain <N>] \
  [--no-academic] [--json] [--budget-tokens <N>]
```

| الخيار | الافتراضي | الوصف |
| --- | --- | --- |
| `<QUERY>` | مطلوب | سؤال البحث أو الموضوع. |
| `--depth <N>` | `1` | عمق التوسيع التكراري (`1..=3`). |
| `--per-domain <N>` | `2` | الحد الأقصى للمصادر المستشهد بها لكل نطاق. |
| `--no-academic` | `false` | تعطيل الاستعلام من الأوراق العلمية (arXiv, Europe PMC, OpenAlex). |
| `--budget-tokens <N>` | `8000` | خيار ضغط عام يحدد ميزانية رموز ضغط البحث. |
| `--json` | `false` | إخراج JSON منظم بدلًا من Markdown المنسق. |

### أداة MCP ومثال JSON

أداة `research` متوفرة في أوضاع `full` و`discover` و`custom` في MCP.

```json
{
  "name": "research",
  "arguments": {
    "query": "WebAssembly component model WASI 0.2 adoption",
    "depth": 2,
    "budget_tokens": 6000,
    "per_domain": 2,
    "academic": true,
    "window": "1y"
  }
}
```

فلاتر التاريخ والمصادر الإضافية في MCP: `window` (`24h`، `7d`، `30d`، `1y`)، `from` (`YYYY-MM-DD`)، `to` (`YYYY-MM-DD`)، `ago` (`7d`، `2w`، `3m`)، `span` (`2024..2025`)، و`sources`.

مخرجات نموذجية (مختصرة):

```markdown
## Evidence Pack: WebAssembly component model WASI 0.2 adoption

WASI 0.2 stabilized the component model interfaces for CLI and HTTP workloads [1].
Tooling across Rust and Go now targets preview2 components directly [2].

### Sources
[1] WASI 0.2 Release Notes — https://wasi.dev/
[2] Component Model Book — https://component-model.bytecodealliance.org/
```

### إعدادات `config.toml`

```toml
[features.research]
enabled = true  # Enable bs research
papers = true   # Enable bs papers
dataset = true  # Enable bs dataset
books = true    # Enable bs books
```

### التخزين المؤقت، حدود المعدل، والأخطاء ذاتية الإصلاح

- عمق التكرار مقيد بصرامة بين `1..=3` لمنع التوسع الجامح.
- يمنع `--per-domain` (افتراضيًا `2`) احتكار موقع SEO واحد أو ويكي لقائمة المراجع.
- يحدد `--budget-tokens` (افتراضيًا `8000`) حجم المخرجات المضغوطة قبل دخولها نافذة سياق LLM.

مثال على مغلّف الخطأ ذاتي الإصلاح (`--json`):

```json
{
  "error": "empty query",
  "why": "research requires a non-empty question or topic.",
  "suggestion": "Provide a research topic after `bs research`.",
  "example": "bs research \"QUIC congestion control\" --depth 2 --per-domain 2"
}
```

### الحدود الصادقة بدون مفاتيح

لا يستخدم `bs research` أي نماذج لغوية LLM أو واجهات بحث مدفوعة. فهو ينتج مقتطفات مرتبة ومُستشهدًا بها بدلًا من مقال نثري كتبه نموذج توليدي. اجمع مخرجاته مع مساعدك المحلي أو نموذج الذكاء الاصطناعي لصياغة الاستنتاجات النهائية، وتحقق من الحقائق المهمة مباشرة من الروابط الأساسية `[1]..[N]`.

### الأسئلة الشائعة

**هل يتطلب `bs research` مفتاح LLM API؟**
لا. فهو ينفّذ توسيع الاستعلام بدون LLM وترتيب RRF وضغط BM25 محليًا.

**ما المصادر الأكاديمية التي يستعلم منها افتراضيًا؟**
arXiv وEurope PMC وOpenAlex. مرّر `--no-academic` (أو `"academic": false` في MCP) لتعطيل الاستعلام الأكاديمي.

**كيف أحدّ عدد النتائج القادمة من نفس الموقع؟**
استخدم `--per-domain 2` (أو `1` لأقصى تنوع في النطاقات).

العودة إلى [فهرس التوثيق](../../../docs/README.md).
