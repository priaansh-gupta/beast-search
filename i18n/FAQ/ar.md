<div dir="rtl">

# الأسئلة الشائعة حول Beast Search (`bs`)

مرجع مباشر ومختصر للمطورين والفرق ووكلاء الذكاء الاصطناعي الذين يستخدمون Beast Search (`bs`) `v0.4.0`.

العودة إلى [README.md](../README/ar.md) · [فهرس التوثيق](../../docs/README.md) · [المزايا](../../FEATURES.md) · [اختبارات الأداء](../../BENCHMARKS.md) · [التثبيت](../../INSTALLATION.md)

---

## 1. التثبيت والتشغيل

### كيف أثبّت Beast Search (`bs`) باستخدام `npx` أو `npm` أو `cargo` أو Docker؟

شغّل `npx @priaansh-gupta/beast-search` (يتطلب Node.js 18+) للتشغيل الفوري وفتح معالج `bs install` التفاعلي. يمكنك أيضاً التثبيت عالمياً عبر `npm install -g @priaansh-gupta/beast-search`، أو البناء من المصدر عبر `cargo install bs-cli` (Rust 1.98+)، أو تحميل الأرشيف الثابت من GitHub Releases، أو تشغيل `ghcr.io/priaansh-gupta/beast-search:latest`. راجع [INSTALLATION.md](../../INSTALLATION.md).

### هل يحتاج `bs` إلى Python أو Node.js أو Deno أو Docker أو Chromium أثناء التشغيل؟

لا. الملف التنفيذي المترجم `bs` مستقل ويعمل بدون Python أو Node.js أو Deno أو Docker أو Chromium بدون واجهة. يعتمد على محاكاة TLS عبر BoringSSL وبيئة QuickJS-NG معزولة دون اتصال.

### ما حجم الملف التنفيذي للإصدار وما سرعة البدء الدافئ؟

الملف التنفيذي `bs.exe` (`v0.4.0`) بحجم `27.774 MiB` (`29,123,072` بايت) مع وسيط بدء دافئ قدره `93.57 ms` (`bs --version`، خمس تشغيلات بين `86.45` و`130.43 ms`).

### ما محررات الأكواد وعملاء MCP الذين يضبطهم `bs install` تلقائياً؟

يكتشف `bs install` العملاء المثبتين ويضبطهم تلقائياً، بما في ذلك Google Antigravity وClaude Code وClaude Desktop وOpenAI Codex CLI وCursor وOpenCode وVS Code Copilot وGemini CLI وWindsurf وCline وZed.

### كيف أعاين التغييرات قبل تطبيقها أو أزيل التثبيت بأمان؟

شغّل `bs install --dry-run` لمعاينة إدخالات MCP دون تعديل أي ملف، ثم `bs install` للتطبيق. وللإزالة دون المساس بخوادم MCP الأخرى، شغّل `bs uninstall`.

### كيف أشغّل حاوية GHCR الدنيا للقراءة فقط أو أتحقق من التحديثات؟

شغّل `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` (مع إضافة `--mode discover` عند الحاجة). وللتحقق من التحديثات، شغّل `bs update --check` ثم `bs update`.

---

## 2. العمل بدون مفاتيح API وخيار BYOK

### ما الأوامر التي تعمل مجاناً بالكامل بدون مفاتيح API؟

البحث المتعدد، والجلب المتخفي، والاستخراج، والزحف، ورسم خريطة الموقع، والبحث العميق من 4 مراحل، و`Shopping & Coupons` (`bs shop`, `bs deals`)، وفحص أمان المهارات، و`jobs`، و`Identity Lookup` (`bs hunter`/`bs osint`)، وتوثيق المطورين، وتدقيق الحزم، و`Papers, Books & Patents` (الوصول المفتوح القانوني)، ومجموعات البيانات، و`Universities & Scholarships`، و`Travel, Visas & Maps`، و`Startups, Investors & Grants`، و`Events, Vendors & Sponsors`، و258 خلاصة أخبار، و`Media, Music & Sound` بدون مفاتيح، و`Fonts & Colors`، وتدقيق `SEO`/`GEO`/`AEO`/`a11y`، وذكاء الملفات المحلي للقراءة فقط — كلها تعمل بدون مفاتيح API.

### متى تُحتاج مفاتيح BYOK الاختيارية وكيف تُمرَّر بأمان؟

لا تُطلب مفاتيح BYOK أبداً للبحث أو الجلب الأساسي. تُستخدم فقط لتغطية أعمق على الشبكات الاجتماعية المقيّدة (X وLinkedIn وInstagram وTikTok وReddit OAuth) أو مزودي الوسائط التجاريين الاختياريين. مرّرها عبر الحقول المقنّعة الأصلية للمضيف (`user_config` و`userConfig` و`variables`) أو متغيرات البيئة المحلية، ولا تلصق المفاتيح في المحادثة أبداً. القوالب `${...}` غير المحددة تُتجاهل ويعود `bs` تلقائياً للوضع المجهول، وتُخفى الأسرار في سجلات `Debug` كـ `[REDACTED]`، ولا يُقرأ ملف المتصفح الشخصي مطلقاً.

### كيف توسّع ملفات `sources/` وOPML 2.0 الخلاصات المجانية؟

يدعم Beast Search **14 طبقة `sources/` آمنة** لإضافة سجلات وخلاصات RSS ومنصات وظائف وأدلة مستثمرين/مجتمعات دون إعادة تجميع، إضافةً إلى استيراد **OPML 2.0** في `bs news`. راجع [docs/sources.md](../../docs/sources.md).

---

## 3. أوضاع MCP وميزانية السياق و`ErrorEnvelope`

### ما الفرق بين أوضاع `lean` و`discover` و`full` و`custom`؟

- `--mode lean` *(الافتراضي)* يعرض `search` و`fetch` بأقل استهلاك للسياق (`1,033` حرف RPC).
- `--mode discover` يعرض `search_tools` و`call_tool` كموجّه ديناميكي لجميع الـ **45** أداة (`1,022` حرف RPC، تقليل **`-96.3%`** مقابل `full`).
- `--mode full` يعرض جميع الـ **45** أداة مباشرةً (أضف `--compact-schemas` لخفض الحجم بنسبة **`-49.7%`** إلى `12,952` حرف RPC).
- `--mode custom --tools <list>` يعرض الأدوات المسموح بها فقط.

### كيف أشغّل `bs mcp` عبر Streamable HTTP مع حماية Bearer؟

شغّل `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`. يفرض `/mcp` حداً للحجم `1 MiB` ومحدد معدل (`120` طلباً/`60` ثانية لكل IP) وفحص `Host`/`Origin` ومصادقة Bearer للربط الخارجي.

### كيف يعمل `ErrorEnvelope` وحدود السياق؟

عند فشل أداة، يعيد `bs mcp` القيمة `isError: true` مع `structuredContent` يتضمن `code` و`message` و`retryable` و`did_you_mean` و`retry_example` و`hint`. وتُحفظ المخرجات الضخمة في ملفات spill محلية (`8 MiB` للملف، `32` ملفاً، `32 MiB` إجمالاً). كما تقلّص الأعلام `--text-only` و`--max-chars` و`--budget-tokens` و`--wrap-untrusted` استهلاك الرموز وتحمي من حقن الأوامر.

---

## 4. بحث الويب والجلب المحمي من البوتات

يدمج `bs search` محركات DuckDuckGo (مع بديل Lite) وBing وYahoo وStartpage وMojeek وWikipedia مع دعم اختياري لـ `BS_SEARXNG_URL` عبر Reciprocal Rank Fusion (`k=60`). في تشغيل `v0.4.0` الموثّق اجتاز **`29 / 30` (`96.67%`)** استعلاماً (`0.7565 s` وسيط، `20.57 MiB` RSS). وفي اختبار الحماية ضد البوتات اجتاز **`44 / 61` (`72.13%`)** موقعاً (`1.4579 s` وسيط، `41.42 MiB` RSS): Akamai `8/8`، PerimeterX `6/6`، AWS WAF `3/3`، Anubis `3/3`، In-house `7/8`، Kasada `2/3`، Cloudflare `10/16`، DataDome `5/11`، Imperva `0/2`، Fastly `0/1`. تعالج `bs-challenge` تحديات Anubis PoW وبيئة QuickJS-NG دون اتصال (`16 MiB` heap، `256 KiB` stack، مهلة `5 s`) مع حماية SSRF وتثبيت DNS (`MAX_REDIRECTS = 5`).

---

## 5. البحث العميق من 4 مراحل

يعمل `bs research` بالكامل بلغة Rust بدون استدعاء LLM عبر 4 مراحل: تصنيف النية (`ResearchIntent`)، البحث والجلب المتوازي (`FreshnessWindow` من `24h` إلى `5y`)، إزالة التكرار بـ MinHash وترتيب MMR والتوسع بخطوتين (2-hop)، ثم التلخيص مع استشهادات `[1]..[N]` وتقارير `FallbackMeta`. اضبط الحجم عبر `--depth` و`--budget-tokens`.

---

## 6. إضافات الذكاء الاصطناعي المحلية الاختيارية

لا يتضمن الملف التنفيذي أي أوزان نماذج مدمجة، ويكون `local_ai.tier` بقيمة `off` افتراضياً. يدعم `compact_stt` الاختياري سبع لغات أوروبية (`en`, `es`, `fr`, `de`, `it`, `pt`, `nl`). تفرض جميع الـ 14 crate التوجيه `#![forbid(unsafe_code)]`، وتعمل جميع الأدوات الـ 43 بالكامل بدون أي sidecar.

---

## 7. أمان المهارات وتثبيت سلسلة التوريد

يفحص `bs skill-search` (أو `bs skill`) ساكنياً بدون تنفيذ بحثاً عن حقن الأوامر (`PI-001..003`)، وتهريب Unicode (`UNI-001..004`)، وتسريب الأسرار (`EXFIL-001..003`)، والتنفيذ الخطر (`EXEC-001..005`)، وتسميم MCP (`MCP-001..004`)، والانتحال (`SUP-001..003`). يمنح درجة `0..=100` وحكماً (`Safe`/`Caution`/`DoNotInstall`) مع أدلة `file:line`. استخدم `--pin` و`--verify-pin` لاكتشاف التغييرات غير المتوقعة. راجع [docs/skill-search.md](../../docs/skill-search.md).

---

## 8. الوظائف (`bs jobs`)

يستعلم `bs jobs` عن **533 جهة توظيف عبر 10 واجهات ATS**، و8 خلاصات عمل عن بُعد، و109 منصات إقليمية، وبحث LinkedIn Guest Jobs العام بدون كوكيز، مع دعم مطابقة السيرة الذاتية وتقييم موثوقية الإعلان. راجع [docs/jobs.md](../../docs/jobs.md).

---

## 9. `Identity Lookup` (`bs hunter` / `bs osint`)

يجمع **480 بصمة اسم مستخدم** و**60 بصمة تقنية متوافقة مع Wappalyzer** وسجلات Certificate Transparency السلبية وتصفية soft-404 وبصمات الأيقونات واستعلامات IANA RDAP وبيانات TweetFeed v1 IOC في ملف Rust واحد سلبي للقراءة فقط ومحمي من SSRF. راجع [docs/hunter.md](../../docs/hunter.md).

---

## 10. الجامعات والتأشيرات والأوراق والكتب والخرائط

- `bs academia`: `uni --compare` و`scholarships` (مع تصدير `.ics`) و`tests` و`exchanges` و`visa` (10 بوابات طلابية رسمية).
- `bs visas --country <ISO2>`: 15 بوابة حكومية رسمية و8 أنواع تأشيرات مع حارس نطاق رسمي ضد الانتحال.
- `bs papers` و`bs books`: الوصول المفتوح القانوني فقط دون تجاوز أي جدران دفع.
- `bs maps`: OpenStreetMap Nominatim وOverpass بدون مفاتيح.

---

## 11. الشركات الناشئة والمستثمرون والتسوق والعروض

- `bs startups --mode`: `launches` و`funding` و`funded` و`launch` و`sponsors` و`investors`.
- `bs investors`: SEC EDGAR `Form D`/`Form C` و`Form ADV` بحد سرعة `110 ms` مع OpenVC وColaeb وFindFunding.vc وFishTank وNFX Signal.
- `bs sponsors`: OpenCollective GraphQL v2 وGitHub Sponsors وJSON-LD وProPublica 990.
- `bs free`: الخطط المجانية والمنح (`--stack`, `--compare`). إسنادات `CC BY 4.0` في [NOTICE](../../NOTICE).
- `bs shop`: المنتجات والباركود وأسعار الصرف Frankfurter (`24h` TTL) وروابط الطيران والقطارات.
- `bs deals`: CheapShark وOzBargain وDealNews وReddit مع حجب مزارع الكوبونات عبر `BLOCKED_COUPON_FARM_DOMAINS`.

---

## 12. الأخبار والوسائط والموسيقى والمجتمعات

- `bs news`: **258** خلاصة RSS/Atom في **32 دولة** مع OPML 2.0 وتقويم Forex Factory.
- `bs media`: Wikimedia وOpenverse وNASA وInternet Archive وMet CC0 وArt Institute of Chicago IIIF وIconify وPoly Haven CC0.
- `bs music`: MusicBrainz وCover Art Archive وListenBrainz وLRCLIB وRadio Browser وWikidata وOpenverse Audio مع تحذيرات الترخيص في `--kind sfx`.
- `bs communities` و`bs doomscroll` و`bs intent` و`bs youtube --list-tracks` و`bs reddit`.

---

## 13. المنصات الاجتماعية وخصوصية BYOK

تعمل أوامر `bs x` و`bs linkedin` و`bs insta` و`bs facebook` و`bs tiktok` عبر نقاط عامة واستعلامات `site:` موثّقة بالنطاق بدون تسجيل دخول. قد تعود نتائج جزئية أو تحذيرات عند القيود الصارمة أو حجب مزود الخدمة (مثل TikTok في الهند). استخدم `--cookie-file` أو `--cdp-url` صراحةً فقط.

---

## 14. ذكاء Git والتوثيق والحزم والتصميم والتدقيق

- `bs git --arch` (Personalized PageRank `alpha=0.85`, 25 تكراراً) و`bs git --advise` (ADR ومخطط Mermaid).
- `bs docs --llms` و`--diff` و`--stackoverflow`.
- `bs pkg`: **12 مستودع حزم** و**9 عائلات ملفات بيان** وفحص OSV و`--upgrade-plan` وSPDX وSBOM.
- `bs design --lint` و`--export dtcg|css|tailwind` و`--breakpoints`.
- `bs ui`: **156 مكتبة UI** و**50 قالباً** و**23 إطار CRO**.
- `bs fonts`: **113 خطاً منتقى** + **`1,700+`** عبر `--fontsource` و`--scale` و`--hygiene`.
- `bs colors`: `--from-image` (حماية `32 MiB`) و`--combos` (WCAG/APCA) و`--shadcn`.
- `bs audit`: أكثر من 125 قاعدة SEO/GEO/AEO و`--a11y` و`--keywords` بأربع إشارات مجانية.

---

## 15. ذكاء الملفات المحلية والبحث في جلسات الذكاء الاصطناعي

يعمل `bs local` (`bs find`/`bs files`) **للقراءة فقط 100%** ويغلق تلقائياً في MCP ما لم تضبط `allow_local_roots` و`features.local.enabled`. يحظر تماماً `.git` و`.ssh` و`.gnupg` و`.aws` و`.kube` و`.azure` و`.env*` ومفاتيح SSH وملفات الاعتماد. يدعم `--props` و`--list-archive` و`--duplicates` و`--all-drives` و`--scan` و`--sessions` (للبحث في سجلات 9 أدوات برمجة بالذكاء الاصطناعي). راجع [docs/local.md](../../docs/local.md).

---

## 16. الترخيص وحزم SDK وحل المشكلات

يُوزّع Beast Search `v0.4.0` بموجب **`AGPL-3.0-only`** ([LICENSE](../../LICENSE)) مع توفر **ترخيص تجاري مزدوج** ([CLA.md](../../CLA.md)). تتوفر حزم SDK لـ **Rust** (`bs-sdk`) و**Python** (`sdk/python/`) و**TypeScript** (`sdk/ts/`) و**Go** (`sdk/go/`). جميع الـ 14 crate تلتزم بـ `#![forbid(unsafe_code)]` (`0` كتل `unsafe {`، `0` ثغرات CVE). للتشخيص شغّل `bs config show` و`bs bench --smoke`.

---

## 17. مقارنة موضوعية بالبدائل

- **Firecrawl:** API سحابي/Docker بالرصيد مقابل ملف Rust محلي واحد (`27.774 MiB`, `AGPL-3.0-only`) بدون مفاتيح.
- **Tavily / Exa / Perplexity Deep Research:** واجهات API مستضافة مقابل بحث ميتا متوازي (`k=60`) وموجّه بحث من 4 مراحل محلياً.
- **Crawl4AI / Playwright:** Python/Node مع Chromium ثقيل مقابل BoringSSL TLS وبيئة QuickJS-NG (`41.42 MiB` RSS).
- **SearXNG:** بحث ميتا عبر Docker/Python مقابل ملف واحد مع ربط اختياري عبر `BS_SEARXNG_URL`.
- **Sherlock / Maigret / Findomain:** أدوات OSINT منفصلة مقابل `bs hunter` المدمج (`480` معرفاً، `60` بصمة تقنية).
- **DataForSEO / Ahrefs:** قواعد بيانات روابط خلفية مدفوعة مقابل `bs audit --keywords` المجاني بأربع إشارات.
- **Snyk Agent Scan / SkillSpector:** ماسحات تجارية مقابل `bs skill-search` المدمج مع `--pin` و`--verify-pin`.

</div>
