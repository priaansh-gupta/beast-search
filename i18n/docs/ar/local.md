# البحث المحلي في الملفات، استخبارات الملفات للقراءة فقط، وبحث جلسات الذكاء الاصطناعي (`bs local`)

يبحث `bs local` (الأسماء البديلة `bs find` / `bs files`) في ملفات المشروع المحلية عبر المسار الضبابي أو محتوى Tantivy BM25 أو الترتيب الهجين، ويراقب المجلدات المعتمدة للأحداث الحية، ويستعلم من سجلات جلسات البرمجة بالذكاء الاصطناعي المحلية عبر تسعة مزودين، ويوفر **استخبارات ملفات للقراءة فقط بنسبة 100%** (`--props`، `--all-drives`، `--list-archive`، `--duplicates`، `--scan`، `--check-scanners`). ويطبّق قائمة سماح مغلقة افتراضيًا `allow_local_roots` ويحظر المسارات الحساسة مثل `.git` و`.ssh` و`.env*` وملفات الاعتماد.

## الجزء 1 — نظرة عامة

لا ينبغي أن يتطلب العثور على ملاحظة محددة أو إعداد أو ملف متنكر أو جلسة تصحيح أخطاء منسية على جهاز مزدحم رفع مجلدك الشخصي إلى السحابة أو تشغيل مفهرس ثقيل في الخلفية.

يوفر Beast Search استخبارات ملفات محلية سريعة وللقراءة فقط تظل مغلقة تمامًا حتى توافق صراحةً على المجلدات المسموح لها بقراءتها. وبمجرد تفعيلها، يمكنك البحث في أسماء الملفات ومحتوياتها، وإلقاء نظرة داخل الأرشيفات دون فك ضغطها، واكتشاف الملفات المكررة، وإجراء فحوصات الأمان، واسترجاع جلسات مساعد الذكاء الاصطناعي السابقة — كل ذلك دون أي إجراءات تدميرية.

لمن هذه الأداة:

- **المطورون** الذين يبحثون في الكود والملاحظات وجلسات البرمجة السابقة بالذكاء الاصطناعي دون فهرسة سحابية.
- **المستخدمون المهتمون بالأمان** الذين يرصدون الملفات المكررة وأنواع الملفات المتنكرة والمحتوى المشبوه محليًا.
- **الباحثون والمستخدمون المتقدمون** الذين يبقون الأرشيفات المحلية قابلة للبحث مع البقاء في وضع القراءة فقط تمامًا.

---

## الجزء 2 — المرجع التقني

### مخطط البنية

```mermaid
flowchart LR
    A["bs local / find / files (CLI / MCP)"] --> B{"الوضع الفرعي"}
    B -- "--sessions" --> C["اكتشاف الجلسات (9 مزودين)"]
    C --> D["فلتر المسارات الحساسة"]
    D --> E["مرتّب ضبابي / مقتطفات (<=8 MiB/file)"]
    B -- "intel flags" --> INTEL["استخبارات للقراءة فقط (bs-local::intel)"]
    INTEL --> IP["--props (SHA-256 + MIME spoof)"]
    INTEL --> IA["--all-drives / --list-archive / --duplicates"]
    INTEL --> IS["--scan (YARA-like + git badge) / --check-scanners"]
    B -- "search / --watch" --> F["SecurityPolicy (fail-closed allow_local_roots)"]
    F --> G{"محظور (.git/.ssh/keys)؟"}
    G -- نعم --> H["LocalError::SensitivePathDenied"]
    G -- لا --> I{"--watch؟"}
    I -- نعم --> J["LocalWatcher (أحداث حية)"]
    I -- لا --> K["Fuzzy / Tantivy BM25 / Hybrid"]
    E --> O["مخرجات نصية أو JSON"]
    IP --> O
    IA --> O
    IS --> O
    J --> O
    K --> O
```

### صيغة CLI والخيارات الدقيقة

```text
bs local [OPTIONS] [QUERY]
```

| الخيار / المعامل | الافتراضي | الوصف |
| --- | --- | --- |
| `[QUERY]` | مطلوب ما لم يُستخدم `--watch` أو `--sessions` | نص استعلام البحث. |
| `--sessions` | `false` | البحث في سجلات جلسات البرمجة بالذكاء الاصطناعي المحلية (`claude`، `claude-desktop`، `codex`، `cursor`، `antigravity`، `pi`، `prime-agent`، `aistudio`، `gemini-cli`). |
| `--allow-local-root <PATH>` | `config.toml` | مجلد جذر مسموح به قابل للتكرار (بدائل: `--root`، `--path`). |
| `--watch` | `false` | بث أحداث نظام الملفات الحية من الجذور المسموحة حتى `Ctrl+C`. |
| `--mode <MODE>` | `hybrid` | وضع البحث: `fuzzy` (`path`)، `bm25` (`content`)، أو `hybrid`. |
| `--limit <N>` | `25` | الحد الأقصى لعدد النتائج المعادة. |
| `--props <PATH>` | لا يوجد | خصائص غنية للقراءة فقط: طوابع ISO-8601 UTC، أعلام، SHA-256 (`<=64 MiB`)، معاينة UTF-8 (`2 KiB`)، واكتشاف انتحال MIME بالبايتات السحرية. |
| `--all-drives` | `false` | سرد الأقراص المثبتة على المضيف. |
| `--list-archive <PATH>` | لا يوجد | سرد أرشيف للقراءة فقط لصيغ `.zip` و`.tar` و`.tar.gz` (دون استخراج؛ يكتشف `zip-slip` والمسارات المطلقة وبادئات الأقراص والبايتات الصفرية). |
| `--duplicates` | `false` | مكتشف الملفات المكررة مجمّعًا بالحجم؛ يحسب SHA-256 المتدفق عند تصادم الأحجام فقط. |
| `--scan <PATH>` | لا يوجد | فحص تهديدات وتوقيعات بلغة Rust خالصة مع قواعد شبيهة بـ YARA وشارة حالة git (**لا يرفع الملفات ولا يشغّلها أبدًا**). |
| `--check-scanners` | `false` | فحص وجود للقراءة فقط لبرامج مكافحة الفيروسات المحلية المثبتة (لا تُشغَّل أبدًا). |
| `--json` | `false` | إخراج JSON منظم بدلًا من أسطر النص المنسقة. |

أمثلة شائعة:

```bash
# بحث هجين في المسار + محتوى BM25 داخل المستودع الحالي
bs local "Cargo.toml" --root . --json

# بحث محتوى BM25 فقط عبر جذرين معتمدين
bs local "SlidingWindowCounter" --allow-local-root ./crates --allow-local-root ./docs --mode bm25

# بحث مسار ضبابي
bs local "install_mcp" --root ./crates --mode fuzzy --limit 10

# البحث في سجلات جلسات البرمجة بالذكاء الاصطناعي المحلية
bs local "mcp_mode" --sessions --json

# مراقبة الجذور المعتمدة للتغييرات الحية (أحداث JSONL)
bs local --watch --root ./crates --json
```

### استدعاء أداة MCP والمخرجات

اسم الأداة: `local` (متوفرة في `bs_run` (1-tool MCP, `53` actions) أو `bs_run` (1-tool MCP, `53` actions) أو ``bs_run` --tools local`). وتستخدم قائمة `allow_local_roots` من `config.toml`.

مثال طلب `tools/call`:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "local",
    "arguments": {
      "query": "SlidingWindowCounter",
      "mode": "hybrid",
      "limit": 5
    }
  }
}
```

مثال بنية مخرجات JSON (من `bs local --json`):

```json
{
  "path_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 82
    }
  ],
  "content_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 6.42,
      "snippet": "pub struct SlidingWindowCounter",
      "modified_unix": 1734758400
    }
  ],
  "warnings": []
}
```

### إعدادات `config.toml`

افتراضيًا تكون قيم `features.local.*` هي `false` التزامًا بمبدأ أقل الصلاحيات والخصوصية:

```toml
allow_local_roots = []

[features.local]
enabled = false
watch = false
ai_sessions = false
```

حدّثها باستخدام `bs config set`:

```bash
bs config set allow_local_roots "/path/to/repo"
bs config set features.local.enabled true
bs config set features.local.watch true
bs config set features.local.ai_sessions true
```

### التخزين المؤقت، الحدود، وقواعد الأمان

- **جذور مغلقة افتراضيًا:** إذا كانت `allow_local_roots` فارغة ولم يُمرّر `--allow-local-root` / `--root` / `--path`، ترفض `SecurityPolicy` البحث العام في الملفات بالخطأ `RootNotAllowed`.
- **قائمة حظر المسارات الحساسة:** تحظر دون شرط مكونات المجلدات `.git` و`.ssh` و`.gnupg` و`.aws` و`.kube` و`.azure`؛ والأسماء الدقيقة `.netrc` و`.npmrc` و`.pypirc` و`.htpasswd` و`credentials` و`credentials.json` و`secrets.json` و`secrets.yaml` و`secrets.yml` و`id_rsa` و`id_ed25519` و`id_ecdsa` و`id_dsa` و`authorized_keys` و`known_hosts`؛ والامتدادات `.pem` و`.key` و`.p12` و`.pfx` و`.kdbx`.
- **الحماية من الهروب عبر الروابط الرمزية:** توحّد المسارات قبل فحص الاحتواء وتطبّع أحرف أقراص Windows وبادئات verbatim (`\\?\`) وUNC.
- **حدود الفهرسة:** يتخطى Tantivy BM25 الملفات الثنائية ويحد الملفات المفهرسة عند `2 MiB` (`DEFAULT_MAX_INDEX_FILE_BYTES`). طول الاستعلام محدود بـ `2,048` حرفًا.
- **حدود سجلات الجلسات:** يفحص `--sessions` حتى `20,000` ملف، بعمق مجلدات أقصى `12`، و`8 MiB` لكل ملف، ويحتفظ بـ `500` تحذير غير فادح.
- **مثال خطأ ذاتي الإصلاح:** تشغيل `bs local` بدون استعلام أو `--sessions` أو `--watch` يعيد رسالة تصحيح واضحة:

```text
Error: bs local requires <query> or --sessions / --watch
```

### الحدود الصادقة بدون مفاتيح

- يعمل `bs local` محليًا بنسبة 100% دون مفاتيح API ودون اتصالات شبكة.
- لا ينفّذ OCR على ملفات PDF الممسوحة ضوئيًا أو الصور ما لم يُهيَّأ ملحق `local_ai` خارجي اختياري صراحةً (`local_ai.tier` افتراضيًا `off`).
- تُتخطى الملفات الثنائية والملفات الأكبر من `2 MiB` وملفات dotfiles الحساسة بدلًا من فهرستها.

### الأسئلة الشائعة

**هل يفحص `bs local` مجلدي الشخصي بالكامل افتراضيًا؟**
لا. `features.local.enabled` يكون `false` و`allow_local_roots` يكون فارغًا افتراضيًا، لذا يجب عليك تمرير `--root` / `--allow-local-root` صراحةً أو حفظ الجذور في `config.toml`.

**ما مساعدي البرمجة بالذكاء الاصطناعي الذين يبحث `--sessions` في سجلاتهم؟**
<!-- sanitize:comparison-start -->
يكتشف السجلات المحلية من Claude Code (`~/.claude/projects`)، وClaude Desktop، وOpenAI Codex (`~/.codex/sessions`)، وCursor، وAntigravity (`~/.gemini/antigravity/brain`)، وPi، وPrime Agent، وGoogle AI Studio، وGemini CLI.
<!-- sanitize:comparison-end -->

**هل يمكنني تشغيل `bs local` داخل MCP؟**
نعم، ولكن فقط بعد إضافة المجلدات المسموحة إلى `allow_local_roots` في `config.toml` وتفعيل أداة `local` في وضع `full` أو `discover` أو `custom`.

## استخبارات الملفات للقراءة فقط (`bs find` / `bs files`)

إضافةً إلى البحث الضبابي/BM25 و`--watch` و`--sessions`، يوفّر `bs-local::intel` استخبارات ملفات **للقراءة فقط بنسبة 100%** دون أي إجراءات تدميرية صامتة:

- **خصائص غنية (`--props`):** طوابع زمنية (ISO-8601 UTC)، أعلام الملف، SHA-256 متدفق (محدود بـ `64 MiB`)، معاينة سريعة UTF-8 (`2 KiB`)، و**اكتشاف انتحال MIME بالبايتات السحرية** (`check_extension_spoof` يبلّغ عن ملفات PE/ELF/السكربتات المتنكرة).
- **سرد الأقراص المتعددة (`--all-drives`):** يعرض الأقراص المثبتة على المضيف.
- **سرد الأرشيف كمجلد (`--list-archive`):** سرد للقراءة فقط لصيغ `.zip` و`.tar` و`.tar.gz` (دون استخراج على القرص؛ يبلغ عن `zip-slip` والمسارات المطلقة وبادئات أقراص Windows والبايتات الصفرية).
- **مكتشف التكرارات (`--duplicates`):** يجمّع حسب الحجم أولًا ثم يحسب SHA-256 المتدفق عند تصادم الأحجام فقط.
- **فحص التهديدات والتوقيعات المحلي (`--scan` و`--check-scanners`):** فاحص تهديدات وتوقيعات بلغة Rust خالصة مع قواعد شبيهة بـ YARA، وشارات حالة git، وفحص وجود للقراءة فقط لبرامج AV المحلية المثبتة (**لا يرفع الملفات ولا يشغّلها تلقائيًا أبدًا**).
- **بوابة الأمان:** أي إجراء تعديلي مستقبلي يتطلب `FileActionPlan` صريحًا مع `ActionConfirmToken` بتأكيد مزدوج.

```bash
# فحص بيانات الملف وSHA-256 واكتشاف انتحال MIME
bs local --props ./suspicious.pdf --json

# سرد الأقراص المثبتة (قراءة فقط)
bs local --all-drives --json

# فحص أرشيف دون استخراجه إلى القرص
bs local --list-archive ./bundle.tar.gz

# العثور على الملفات المكررة تحت جذر معتمد
bs local --duplicates --root ./docs --json

# فحص استدلالي / شبيه بـ YARA بلغة Rust خالصة + فحص برامج AV المحلية
bs local --scan ./download.bin --json
bs local --check-scanners
```

العودة إلى [فهرس التوثيق](../../../docs/README.md).
