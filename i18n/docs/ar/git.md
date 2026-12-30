# استخبارات Git (`bs git`)

`bs git` أداة سطر أوامر **لاستخبارات Git** متعددة المنصات بدون مفاتيح API و**`codebase pagerank architecture map rust cli`**. تحوّل المستودعات العامة أو المجلدات المحلية إلى ملخصات جاهزة لـ LLM (`--ingest`، `--compress`)، ومخططات وحدات Mermaid (`--diagram`)، وموسوعات وحدات (`--wiki`)، وخرائط معمارية Personalized PageRank من 4 طبقات (`--arch`)، وسجلات قرار معمارية ADR بلغة Rust خالصة مع حساب السعة (`--advise`).

العودة إلى [فهرس التوثيق](../../../docs/README.md) · [البحث في التوثيق](../../../docs/docs.md) · [الحزم](../../../docs/pkg.md)

## الجزء 1 — نظرة عامة

عادةً ما تستغرق قراءة قاعدة برمجية غير مألوفة ساعة من النقر بين المجلدات وفتح الملفات المتداخلة وتخمين أي وحدة تستورد الأخرى. وعندما تريد من مساعد ذكاء اصطناعي شرح مكتبة أو رسم معماريتها أو صياغة سجل قرار معماري، فإن لصق الملفات يدويًا يهدر السياق ويفوّت الصورة الكاملة.

يحوّل Beast Search أي مستودع محلي أو عام إلى ملخص واضح خلال ثوانٍ. أنشئ خريطة مرتبة للرموز والطبقات الرئيسية، أو صُغ سجل قرار معماري عملي يتضمن مفاضلات التخزين والتخزين المؤقت والتوسع ومخططًا مرئيًا.

لمن هذه الأداة:

- **المهندسون** الذين يتعرفون على مكتبات ومشاريع مفتوحة المصدر غير مألوفة دون استكشاف يدوي بطيء.
- **المعماريون وقادة التقنية** الذين يصوغون سجلات معمارية واضحة ومفاضلات نظام بسرعة.
- **وكلاء البرمجة بالذكاء الاصطناعي** الذين يتنقلون في المستودعات الكبيرة بإيجاز بدلًا من حشو ملفات كاملة في السياق.

---

## الجزء 2 — المرجع التقني

### البنية

```mermaid
flowchart LR
    Input["الهدف (owner/repo أو رابط متعدد المنصات أو مسار محلي أو استعلام)"] --> Dispatch["CLI: bs git / MCP: git"]
    Dispatch -->|"ingest / diagram / wiki"| Loader["محمّل مصدر المستودع (أرشيف أو نظام ملفات محلي)"]
    Dispatch -->|"--arch"| PPR["Personalized PageRank من 4 طبقات (alpha=0.85, 25 iters)"]
    Dispatch -->|"--advise"| Adv["مستشار تصميم الأنظمة بلغة Rust خالصة (ADR + Sizing + Mermaid)"]
    Dispatch -->|"--search / --awesome"| Reg["بحث السجلات (GitHub, crates.io, npm, PyPI)"]
    Loader --> Parse["ماسح وفلتر AST / الاستيراد"]
    Parse --> OutDigest["ملخص LLM (--compress)"]
    Parse --> OutDiag["مخطط وحدات Mermaid"]
    Parse --> OutWiki["موسوعة وحدات و llms.txt"]
    PPR --> OutArch["خريطة رموز هيكلية (--budget-tokens)"]
    Adv --> OutAdv["ADR من صفحة واحدة + CAP/PACELC + flowchart LR"]
    Reg --> OutList["نتائج مرتبة (نص أو --json)"]
```

### صيغة CLI والخيارات

```text
bs git <target> [target_arg] [OPTIONS]
```

| الخيار | الافتراضي | الغرض |
| :--- | :--- | :--- |
| `<target>` | مطلوب | معرّف مستودع (`owner/repo`)، رابط (متعدد المنصات)، مسار محلي، أو اسم إجراء (`search`، `ingest`، `diagram`، `wiki`). |
| `[target_arg]` | لا يوجد | معامل الهدف عند استخدام اسم إجراء بديل (مثل `bs git search tokio`). |
| `--ingest` | الوضع الافتراضي | إدخال المستودع في ملخص جاهز لـ LLM. |
| `--compress` | `false` | إزالة التعليقات والأسطر الفارغة لتقليص حجم الملخص. |
| `--diagram` | `false` | توليد مخطط معماري للوحدات/الاستيراد بصيغة Mermaid. |
| `--wiki` | `false` | توليد موسوعة وحدات وفهرس `llms.txt`. |
| `--arch` | `false` | بناء خريطة رموز Personalized PageRank من 4 طبقات (`alpha=0.85`، 25 تكرارًا عبر حواف import/def/ref) مع ملاءمة هيكلية وحذف الذيل حسب حد الرموز. |
| `--budget-tokens <N>` | لا يوجد | تحديد سقف ميزانية الرموز (مفيد خصوصًا مع `--arch` و`--ingest`). |
| `--advise` | `false` | إصدار ADR من صفحة واحدة مع مفاضلات التخزين/API/التخزين المؤقت/الطوابير، وموقف CAP/PACELC، وأنماط الفشل، وتقدير السعة QPS/التخزين/النقل الخارجي، ومخطط Mermaid `flowchart LR`. |
| `--search <ecosystem>` | لا يوجد | البحث في سجل الحزم (`github`، `crates`، `npm`، أو `pypi`). |
| `--awesome` | `false` | البحث في مستودعات `awesome-*` المختارة. |
| `--branch <ref>` | الفرع الافتراضي | فرع أو مرجع git اختياري. |
| `--subpath <dir>` | جذر المستودع | فلتر مسار فرعي اختياري داخل المستودع. |
| `--limit <n>` | `10` | الحد الأقصى لنتائج البحث. |
| `--json` | `false` | إخراج JSON منظم. |

### أمثلة

```bash
bs git BurntSushi/ripgrep
bs git ingest BurntSushi/ripgrep --compress --subpath crates/regex
bs git diagram https://github.com/tokio-rs/tokio --branch tokio-1.x
bs git wiki ./my-local-repo
bs git ./my-local-repo --arch --budget-tokens 4000
bs git "multi-tenant webhook queue 10k qps" --advise
bs git search "async runtime" --search crates --limit 5
bs git --awesome rust
```

### أداة MCP

اسم الأداة: `git` (متوفرة في أوضاع `full` و`custom` و`discover`؛ جزء من كتالوج `full` المكوّن من **39 أداة**).

**الطلب:**

```json
{
  "name": "git",
  "arguments": {
    "action": "diagram",
    "target": "BurntSushi/ripgrep",
    "compress": true,
    "limit": 10
  }
}
```

**استجابة نموذجية (مختصرة):**

```json
{
  "target": "BurntSushi/ripgrep",
  "action": "diagram",
  "format": "mermaid",
  "content": "flowchart TD\n  rg[\"crates/core\"] --> grep[\"crates/grep\"]"
}
```

### إعدادات `config.toml`

```toml
mcp_mode = "custom"
enabled_tools = ["search", "fetch", "git"]

[output]
json = false
lean = true
ansi = true
```

### التخزين المؤقت، حدود المعدل، والأخطاء ذاتية الإصلاح

- تفرض نقاط نهاية المنصات العامة حدود معدل مجهولة لكل عنوان IP. استخدم `--subpath` و`--compress` لإبقاء القراءات عن بُعد صغيرة، ومرّر مسار مجلد محلي متى توفرت لديك نسخة على القرص.
- الإجراءات غير المعروفة أو الأهداف غير الصالحة تُصدر `ErrorEnvelope`:

```json
{
  "error": "config",
  "message": "Invalid target or unsupported ecosystem",
  "retry_example": "bs git search tokio --search crates --limit 5",
  "hint": "Pass owner/repo, a valid http(s) URL, a local path, or use --search github|crates|npm|pypi."
}
```

### الحدود بدون مفاتيح

- يعمل بدون مفاتيح API للمستودعات العامة وبحث السجلات العامة (`github`، `crates`، `npm`، `pypi`).
- لا يتم الوصول إلى المستودعات الخاصة عن بُعد أبدًا؛ افحصها محليًا بتمرير مسار نظام الملفات.
- قد يؤدي الضغط الكثيف المجهول على API إلى حدود معدل مؤقتة HTTP 403/429 حتى انتهاء نافذة إعادة الضبط لدى المصدر.

### الأسئلة الشائعة

**هل يمكنني تشغيل `bs git` على مستودع محلي خاص؟**
نعم. مرّر مسار المجلد المحلي مثل `bs git ./private-service --arch --budget-tokens 4000`. يبقى كل شيء محليًا.

**هل يغيّر `--compress` سلوك الكود أو المعرّفات؟**
لا. يزيل التعليقات والأسطر الفارغة المتكررة لتقليل استهلاك الرموز مع الإبقاء على البنية النحوية سليمة.

[فهرس التوثيق](../../../docs/README.md)
