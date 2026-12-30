# خادم MCP لـ Beast Search (`bs mcp`)

يعرض `bs mcp` أداة Beast Search كخادم بروتوكول سياق النماذج (MCP) عبر `stdio` (افتراضيًا) أو Streamable HTTP (`/mcp`). ويدعم أربعة أوضاع عرض (`lean` و`discover` و`full` و`custom`) عبر **39 أداة** حتى تبقى مساعدات البرمجة ضمن ميزانيات سياق ضيقة مع إبقاء كل قدرات الويب والتطوير والبحث والمحلية في متناول اليد.

## الجزء 1 — نظرة عامة

يستهلك تحميل العشرات من تعريفات الأدوات المطوّلة في كل محادثة نافذة سياق مساعد الذكاء الاصطناعي حتى قبل أن تطرح سؤالك الأول. وتضطر الفرق في النهاية إلى تعطيل أدوات مفيدة لمجرد ترك مساحة لعملها الفعلي.

يحلّ Beast Search مشكلة تضخم الأدوات عبر مستويات عرض مرنة داخل خادم محلي واحد خفيف الوزن. أبقِ مساعدك خفيفًا للغاية باستخدام أداتي اكتشاف ديناميكي فقط، أو ركّز على البحث والقراءة الأساسيين، أو فعّل الوصول المدمج أو الكامل للأدوات كلما استدعى سير العمل ذلك — مع إرشادات خطأ ذاتية الإصلاح واقتطاع تلقائي للنتائج الضخمة.

لمن هذه الأداة:

- **المطورون** الذين يُبقون مساعدي البرمجة بالذكاء الاصطناعي سريعين ومركزين دون إهدار ميزانية الموجه على مخططات غير مستخدمة.
- **الفرق والمستضيفون الذاتيون** الذين يستبدلون جسور API السحابية متعددة الحاويات بخادم أدوات محلي واحد.
- **بنّاءو الوكلاء** الذين يكتشفون ويستدعون أدوات بحث ويب متخصصة عند الطلب.

---

## الجزء 2 — المرجع التقني

### مخطط البنية

```mermaid
flowchart LR
    A["مضيف MCP (IDE / وكيل)"] --> B{"النقل"}
    B -- "stdio (افتراضي)" --> C["serve_stdio"]
    B -- "--http (/mcp)" --> D["serve_http (axum)"]
    D --> E["Auth / Host / Origin + محدد المعدل (120/60s)"]
    C --> F["McpServer (4 أوضاع عرض)"]
    E --> F
    F -- "lean (1,033 chars)" --> G["search + fetch"]
    F -- "discover (1,022 chars, -96.3%)" --> H["search_tools + call_tool"]
    F -- "full (39 tools, 25,680 / 12,952 compact)" --> I["كل الأدوات الـ 39"]
    F -- "custom" --> J["--tools / config.toml"]
    G --> K["Work Semaphore (4) + PageCache (16 / 4 MiB / 5m TTL)"]
    H --> K
    I --> K
    J --> K
    K --> L["حزم الأدوات + حماية ملفات الفيض (<=8 MiB/file)"]
    L --> M["ErrorEnvelope ذاتي الإصلاح عند الخطأ"]
```

### صيغة CLI والخيارات الدقيقة

```text
bs mcp [OPTIONS]
```

| الخيار | الافتراضي | الوصف |
| --- | --- | --- |
| `--http` | `false` | التشغيل عبر Streamable HTTP (`POST /mcp`) بدلًا من `stdio`. |
| `--host <HOST>` | `127.0.0.1` | مضيف الربط لـ `--http`. |
| `--port <PORT>` | `8080` | منفذ الربط لـ `--http`. |
| `--auth-token <TOKEN>` | env `BEAST_MCP_AUTH_TOKEN` | رمز Bearer مشترك لـ `--http`. |
| `--allowed-host <HOST>` | لا يوجد | قيم ترويسة `Host` المسموحة للحماية من DNS rebinding (قابل للتكرار). |
| `--no-auth` | `false` | السماح بـ `--http` بدون مصادقة على واجهات غير loopback. |
| `--mode <MODE>` | `lean` | ملف الأدوات: `lean` أو `discover` أو `full` أو `custom`. |
| `--compact-schemas` | `false` | إزالة النصوص المطولة والتعليقات التوضيحية من `tools/list` ومخططات الاكتشاف الكسول. |
| `--tools <LIST>` | لا يوجد | قائمة أدوات MCP المفعّلة مفصولة بفواصل (تُستخدم مع `bs_run` (1-tool MCP, `53` actions)). |
| `--extended-params` | `false` | إظهار `format` و`css_selector` في أداة `fetch` ضمن وضع `lean`. |
| `--wrap-untrusted` | `false` | تغليف استجابات الأدوات الخارجية غير الموثوقة بوسوم حدود صريحة ضد حقن التعليمات. |
| `--no-fallbacks` | `false` | تعطيل وكلاء المستخدم البديلين لمعاينة الروابط عند الحظر. |
| `--cdp-url <WS_URL>` | لا يوجد | نقطة نهاية Chromium WebSocket CDP خارجية اختيارية (`ws://...`). |

تنطبق خيارات الضغط العامة أيضًا على `bs mcp`: `--text-only` و`--max-chars <N>` و`--budget-tokens <N>`.

أمثلة شائعة:

```bash
# خادم stdio الافتراضي في وضع lean (search + fetch)
bs mcp

# موجّه الاكتشاف التدريجي بأداتين مع مخططات مدمجة
bs mcp --compact-schemas

# مجموعة مخصصة عبر stdio
bs mcp

# Streamable HTTP مع مصادقة Bearer وقائمة سماح Host
BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080
```

### أوضاع MCP وJSON جاهز للنسخ

في وضع `discover`، لا يعرض `tools/list` سوى `call_tool` و`search_tools`.

مثال طلب `search_tools`:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "search_tools",
    "arguments": {
      "query": "docs",
      "category": "dev",
      "include_schema": true,
      "limit": 5
    }
  }
}
```

مثال طلب `call_tool`:

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/call",
  "params": {
    "name": "call_tool",
    "arguments": {
      "name": "fetch",
      "arguments": {
        "url": "https://example.com"
      }
    }
  }
}
```

مقطع إعداد `mcpServers` يدوي قياسي:

```json
{
  "mcpServers": {
    "beast-search": {
      "command": "/usr/local/bin/bs",
      "args": ["mcp", "--mode", "discover"]
    }
  }
}
```

### إعدادات `config.toml`

عند تشغيل `bs_run` (1-tool MCP, `53` actions) بدون `--tools`، يحمّل `bs mcp` قائمة `enabled_tools` من `config.toml`. كما يقرأ `allow_local_roots` لأداة `local`.

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
allow_local_roots = []
```

### التخزين المؤقت، حدود المعدل، وقواعد الأمان

- **`PageCache` (`bs-mcp`):** ذاكرة LRU مؤقتة في الذاكرة مفهرسة بـ `(url, format, outline, prune, no_links, max_chars)`. تحتفظ حتى بـ `16` صفحة (`KEPT_PAGES`)، بحد أقصى `4 MiB` إجمالًا (`MAX_CACHE_BYTES`)، ومع TTL قدره `5 دقائق` (`PAGE_TTL = 300s`).
- **تجزئة `fetch`:** تعيد حتى `40,000` حرف لكل جزء من `fetch` (`PAGE_CHARACTERS`). مرّر `offset` للتصفح.
- **تزامن العمل:** محدود بـ `4` استدعاءات أدوات متزامنة (`WORK_CONCURRENCY`).
- **حدود نقل HTTP (`--http`):** يحدّ `POST /mcp` حجم أجسام الطلبات عند `1 MiB` (`MAX_BODY`)، ويطبّق محدد معدل بنافذة منزلقة بمعدل `120` طلبًا كل `60` ثانية لكل IP عميل، ويتحقق من ترويستَي `Origin` و`Host` ضد DNS rebinding، ويفرض مصادقة Bearer على واجهات غير loopback ما لم يُمرَّر `--no-auth` صراحةً.
- **حدود حقن التعليمات:** مرّر `--wrap-untrusted` لفصل المحتوى الخارجي المعاد إلى النموذج.
- **مثال خطأ ذاتي الإصلاح:** تمرير رابط CDP غير صالح يفشل قبل تشغيل الخادم مع رسالة تحقق صريحة، واستدعاء أداة غير معروفة في وضع `discover` يوجّهك إلى فحص `search_tools`.

### الحدود الصادقة بدون مفاتيح

- لا يلزم وجود أي مفاتيح API أو متصفحات بدون واجهة خارجية للأدوات الأساسية `search` و`fetch` و`docs` و`research` و`pkg` و`dataset` و`jobs` و`books` و`ui` و`fonts` و`colors` و`apis` و`free`.
- المصادر الاجتماعية المقيدة (مثل X أو LinkedIn أو Instagram أو TikTok أو نقاط نهاية Reddit محدودة المعدل) تعيد تحذيرات صريحة بدلًا من النجاح الصامت بمخرجات فارغة.
- `--cdp-url` اختياري ويتصل فقط بمتصفح يعمل بالفعل إذا اخترت تزويده.

### الأسئلة الشائعة

**بأي وضع MCP يجب أن أبدأ؟**
استخدم `lean` إذا كنت تحتاج فقط إلى بحث الويب والجلب بأقل تكلفة سياق، أو `discover` إذا كنت تريد الوصول إلى كل المجالات عبر أداتي توجيه فقط (`search_tools` و`call_tool`).

**هل يتطلب `--http` مصادقة؟**
روابط loopback (`127.0.0.1`) تعمل للعملاء المحليين. أما للربط غير loopback فعيّن `--auth-token` (أو `BEAST_MCP_AUTH_TOKEN`)؛ إذ يُرفض الربط البعيد غير المصادَق ما لم تمرّر `--no-auth`.

**كيف أقلل استهلاك الرموز من تعريفات الأدوات؟**
اجمع بين `bs_run` (1-tool MCP, `53` actions) و`--compact-schemas`، مما يحافظ على `name` و`inputSchema.type` و`required` و`enum` وأنواع الخصائص المتداخلة مع إزالة النصوص المطولة والتعليقات التوضيحية.

## مستويات المخططات الموثقة والإصلاح الذاتي في `v0.2.0`

| وضع MCP | الأدوات | أحرف RPC | أدوات JSON | الرموز المقدّرة | التوفير مقابل `full` |
| --- | --- | --- | --- | --- | --- |
| **`discover`** | `2` (`search_tools`, `call_tool`) | **`1,022`** | `941` | `~235` | **`-96.3%`** |
| **`lean`** | `2` (`search`, `fetch`) | **`1,033`** | `989` | `~247` | — (تحت حد `1,100` حرف) |
| **`full --compact-schemas`** | **`39`** | **`12,952`** | `12,871` | `~3,218` | **`-49.7%`** |
| **`full`** | **`39`** | **`25,680`** | `25,599` | `~6,400` | خط الأساس |

- **حماية اقتطاع ملفات الفيض:** تُضغط مخرجات الأدوات الضخمة في مكانها وتُحفظ في ملف فيض محلي (`MAX_SPILL_FILE_BYTES = 8 MiB`، `MAX_SPILL_FILES = 32`، `MAX_SPILL_TOTAL_BYTES = 32 MiB`) مع التلميح `[Truncated — Full output saved: <path>]`.
- **`ErrorEnvelope` ذاتي الإصلاح:** تُصدر أخطاء الأدوات تشخيصات منظمة (`blocked_captcha`، `rate_limited`، `upstream_timeout`، `not_found`، `network_error`، `invalid_query`) مع حقول `did_you_mean` و`retry_example` و`hint` حتى يتمكن الوكلاء من تصحيح أنفسهم في دورة واحدة.
- **تلميح إعداد أولي غير حاجب:** عندما يكون `first_run_seen == false` ويكون `remind_after_sessions` غير معيّن، يعرض `mcp` تلميحًا مدمجًا من 4 خيارات (Lean الافتراضي بدون مفاتيح، تخصيص الوضع/الميزات، ملاحظة BYOK اختيارية للشبكات الاجتماعية فقط، التذكير لاحقًا) دون حجب `stdio` أو طلب مفاتيح/رموز OTP في المحادثة.

[فهرس التوثيق](../../../docs/README.md)
