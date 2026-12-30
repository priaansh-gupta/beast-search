<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs): بغیر API کلید کے Rust ویب سرچ، اسٹیلتھ فیچ، ڈیپ ریسرچ، شاپنگ و کوپن، Identity Lookup، اور 1-tool MCP سرور" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="ریلیز v0.5.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 پیور سیف-Rust کریٹس" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="1-tool MCP bs_run (53 ایکشنز)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 گائیڈز" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="لائسنس: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**صرف ویب سرچ کرنے کے لیے فی کریڈٹ API فیس دینا یا گیگا بائٹس ہیڈلیس Chrome چلانا بند کریں۔**
**ایک پیور سیف-Rust بائنری (`v0.5.0`، MSRV `1.101`) آپ کو 40 زیرو-کی سرچ، ریسرچ، مارکیٹ اور انٹیلیجنس ورک فلو فراہم کرتی ہے: CLI، 1-tool MCP سرور (`bs_run`، `readOnlyHint: true`، `53` کینونیکل ایکشنز)، اور 4 زبانوں کے SDK کے طور پر۔**

Python، Node.js، Deno، Docker، یا Chromium کی ضرورت نہیں۔ کوئی لازمی API کلید نہیں۔ انسٹال ہونے پر `bs` اپنا **کسٹم پیکڈ لوکل رن ٹائم** (`static-embed` آن ڈیوائس سیمیٹک انڈیکسنگ، ڈسک پر `~29 MiB` کیش / `~3.7 MiB` پیکڈ، SHA-256 تصدیق شدہ) سیٹ اپ کرتا ہے تاکہ سیمیٹک انڈیکسنگ **100% لوکل طور پر آپ کے CPU پر** بغیر کسی کلاؤڈ کال اور ہموار آف لائن فال بیک کے ساتھ چلے۔ اسٹرکچرڈ ایکسٹریکشن (`compact-extract`) تیز پیور-Rust ڈیٹرمینسٹک پارسر (`JSON-LD`، ہائیڈریشن بلابز، HTML ٹیبلز، DOM ڈینسٹی، PDF/مارک اپ ایکسٹریکٹرز) چلاتا ہے بغیر کسی نیورل ایکسٹریکشن ڈاؤن لوڈ کے۔

```bash
npx @priaansh-gupta/beast-search
```

*فوری چلتا ہے اور انٹرایکٹو `bs install` سیٹ اپ شروع کرتا ہے۔ Homebrew، Scoop، Cargo، Python (`uvx`)، اور Docker کے لیے [تمام انسٹالیشن اختیارات](#فوری-انسٹالیشن-اور-اپنے-ai-ایجنٹ-کو-منسلک-کریں) دیکھیں۔*

**[فوری انسٹالیشن](#فوری-انسٹالیشن-اور-اپنے-ai-ایجنٹ-کو-منسلک-کریں)** · **[خصوصیات](../../FEATURES.md)** · **[دستاویزات (68 گائیڈز)](../../docs/README.md)** · **[بینچ مارکس](../../BENCHMARKS.md)** · **[FAQ](../FAQ/ur.md)** · **[SDKs](#sdks-اور-پیکیجز)** · **[سکیورٹی اور لائسنس](#سکیورٹی-پرائیویسی-اور-لائسنس)**

---

## فیچر میٹرکس

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search 40 کارڈ فیچر میٹرکس (20 بائیں، 20 دائیں)" width="100%" />
</p>

| بنیادی ویب، AI، ڈیو اور ڈیزائن | ایکوسسٹم، ڈسکوری اور روزمرہ زندگی |
| :--- | :--- |
| **ویب سرچ**: بغیر API کلید کے متعدد سرچ انجنز سے صاف اور رینک کردہ نتائج | **اسٹارٹ اپس، انویسٹرز اور گرانٹس**: نئی لانچز، فعال فنڈنگ، انویسٹر فائلنگز اور نان ڈائلیوٹو گرانٹس ٹریک کریں |
| **اسٹیلتھ فیچ**: اضافی براؤزر میموری کے بغیر جدید اور محفوظ ویب صفحات صاف انداز میں پڑھیں | **Lead Finder**: اخلاقی B2B/B2C پبلک کمپنی اور کمیونٹی بائنگ سگنلز دریافت کریں |
| **اسمارٹ ایکسٹریکٹ**: الجھے ہوئے صفحات، PDFs، دستاویزات اور شیٹس کو واضح Markdown میں بدلیں | **ایونٹس، وینڈرز اور اسپانسرز**: وینیوز، مقامی وینڈرز، عوامی کمیونٹیز اور ماضی کے اسپانسرز تلاش کریں |
| **ڈاکومنٹ انڈیکس**: بغیر ایمبیڈنگ سیکشن ٹریز، بوائلر پلیٹ اسکورنگ اور صاف ٹیبل ایکسٹریکشن | **شاپنگ اور کوپنز**: دنیا بھر کی مصنوعات کا موازنہ کریں، کرنسی کے مطابق قیمتیں دیکھیں اور دیانتدار ڈیلز تلاش کریں |
| **سائٹ کرال اور میپ**: چند سیکنڈ میں پوری سائٹ کا ڈھانچہ، سائٹ میپس اور اہم صفحات دریافت کریں | **قانونی اور مالیات**: 7 دائرہ اختیار میں سرکاری قوانین، ریگولیشنز، کیس لا اور عوامی فائلنگز تلاش کریں |
| **ڈیپ ریسرچ**: مصدقہ اور تازہ ذرائع سے حوالہ جات پر مبنی منظم بریف حاصل کریں | **صارفین کا تحفظ (Consumer Safety)**: 26 ذرائع سے عالمی ریکالز، ادویات کے لیبلز، قیمتیں اور فوڈ اسکور چیک کریں |
| **ملٹی سٹیپ ورک فلو**: 10 تیار `recipes/*.json` پری سیٹس کے ساتھ 32 مرحلوں کے DAG ورک فلو جوڑیں | **APIs، فری ٹیئرز اور متبادلات**: منتخب عوامی APIs براؤز کریں اور کسی بھی پروجیکٹ کے لیے مفت اسٹارٹر اسٹیک بنائیں |
| **پرائس اور پیج واچ**: آل ٹائم لو قیمتیں، ری اسٹاک فلپس اور JSONPath/CSS پیج ڈفس لوکل طور پر ٹریک کریں | **عالمی مارکیٹس، تجارت اور کرپٹو**: ریڈ اونلی میکرو، تجارت اور مارکیٹ انڈیکیٹرز (`markets` #53) لازمی ڈسکلیمر کے ساتھ |
| **آن ڈیوائس انٹیلیجنس**: `static-embed` CPU سیمیٹک انڈیکسنگ (`~29 MiB` کیشڈ) + ڈیٹرمینسٹک اسٹرکچرڈ ایکسٹریکشن | **ملازمتیں اور بھرتی**: پیور-Rust ATS پارسر، ملٹی بورڈ اسپیکس، JSON-LD، زیرو-LLM فیسٹس اور `bs jobs --analyze` |
| **اسکل سرچ**: ایجنٹ اسکلز دریافت کریں اور سیٹ اپ میں شامل کرنے سے پہلے خطرات کے لیے اسکین کریں | **ویب اور شناخت کی تصدیق**: پیسو `bs hunter --site` (ہیڈرز، TLS، DoH DNS، بلاک لسٹس) + فٹ پرنٹس |
| **لائیو ڈوکس**: پرانے اندازوں کے بجائے تازہ ترین فریم ورک، لائبریری اور زبان کی دستاویزات حاصل کریں | **یونیورسٹیاں اور اسکالرشپس**: عالمی اداروں، وظائف، داخلہ امتحانات اور ایکسچینج پروگرامز کا موازنہ کریں |
| **اوپن ڈیٹاسیٹس**: کراس سورس ری رینکر، HF لائسنسز و پری ویو، اور ہیورسٹک کوالٹی چیکس | **پیپرز، کتب اور پیٹنٹس**: arXiv، bioRxiv، medRxiv، Crossref، BibTeX/RIS اور پروونینس لیجرز |
| **پیکیج سیفٹی اور بگز**: `bs vuln`/`cve`/`sec` (NVD 2.0، KEV، EPSS، OSV، GHSA، MITRE) + SARIF ایکسپورٹ | **خبریں اور رجحانات**: `quick-xml`/`feed-rs` (`bs-social::news`) کے ذریعے اسٹریمنگ RSS/Atom فیڈز، کیلنڈرز اور ٹرینڈز |
| **سکیورٹی اسکینر**: پیسو اسٹیٹک سیکرٹ رولز، OWASP لنکس، PR ڈف گیٹنگ اور ٹرائی ایج اسکیماز | **میڈیا، میوزک اور ساؤنڈ**: مفت تصاویر، ویڈیوز، آئیکنز، ٹریکس، لیرکس، ریڈیو اور ساؤنڈ ایفیکٹس حاصل کریں |
| **Git Intelligence**: `bs git --anatomy`، PageRank میپس، ADR مشورے اور `estimated_tokens_saved` رسیدیں | **Reddit اور Discord**: حقیقی گفتگو، مسائل اور فعال عوامی سرورز دریافت کریں |
| **SEO، GEO اور AEO**: رینکنگ کے خلا، AI تیاری، کی ورڈز اور ایکسیسیبلٹی اصلاحات تلاش کریں | **X اور Threads**: مائیکرو بلاگز پر عوامی گفتگو، اپ ڈیٹس اور مباحث ٹریک کریں |
| **ڈیزائن سسٹمز**: لائیو سائٹس سے رنگ، اسپیسیز اور ٹوکنز نکال کر استعمال کے قابل اسپیکس بنائیں | **YouTube، TikTok اور IG**: Shorts/embed/live IDs، `oEmbed`، کیپشنز اور اختیاری `--media-sidecar` |
| **UI اور تھیمز**: منتخب کمپوننٹ لائبریریوں، تھیم پری سیٹس اور کنورژن پیٹرنز سے انتخاب کریں | **سفر، ویزا اور میپس**: سرکاری ویزا گائیڈز اور مقامی مقامات کی بھرپور معلومات دیکھیں |
| **فونٹس اور رنگ**: اوپن فونٹس دریافت کریں، فلوئڈ ٹائپ اسکیل بنائیں اور قابلِ رسائی پیلیٹس چیک کریں | **فائل سرچ**: `grep-searcher`، ڈپلیکیٹس، میٹا ڈیٹا، خطرات اور AI چیٹس کے لیے لوکل فائلیں محفوظ طریقے سے چیک کریں |
| **Intent اور Pain Points**: سینٹیمینٹ اسکورنگ کے ساتھ بائر انٹینٹ گفتگو، شکایات اور موازنے دریافت کریں | **اینالیٹکس اور مانیٹرنگ**: `bs status --json`، `bs analytics` (`redb`)، `bs hook`، اور ہفتہ وار سورس کینریز |

---

## بینچ مارکس اور مصدقہ `v0.5.0` حقائق

حتمی LLVM PGO `bs 0.5.0` بینچ مارک اعداد و شمار [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) اور [`BENCHMARKS.md`](../../BENCHMARKS.md) میں ٹریک کیے جاتے ہیں۔

| میٹرک | مصدقہ `v0.5.0` نتیجہ | تفصیل |
| :--- | :--- | :--- |
| **ورک اسپیس اور ٹول چین** | **`14` پیور سیف-Rust کریٹس** | MSRV **`1.101`** (Rust `1.101.0`، Edition `2024`، `trim-paths = "object"`) |
| **خودکار ٹیسٹس** | **`6,414` Rust (+ `53` doc) + `75` Go/Py/TS = `6,489`** | `0` ناکام، `0` نظرانداز |
| **سکیورٹی اور لائسنسز** | **`0` CVEs · `cargo deny` exit `0`** | `#![forbid(unsafe_code)]`، `96` مصدقہ کلون لیجر اندراجات |
| **ڈیٹا پیکس (`ruzstd`)** | **`10` Tier-A پیکس (`636,640 B`)** | `15 MiB` کیپ کے مقابلے میں کمپریسڈ (`4.05%`) |
| **MCP `bs_run` (200 کالز)** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1` ٹول (`53` ایکشنز)، `11.71 MiB` RSS، `0` ایررز |
| **کولڈ اسٹارٹ اور بائنری (PGO `v0.5.0`)** | **`53.74 ms` میڈین (`--version`)** | `55.86 ms` `status --json`، `44.74 MiB` (`46,909,440` B)، `0.10%` 1k-req ڈرفٹ |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.5.0 بینچ مارک موازنہ" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### کب جوڑیں / موازنہ

عام اوپن سورس اور ہوسٹڈ ورک فلوز کے ساتھ غیر جانب دارانہ تقابل:

| طریقہ کار | Beast Search (`bs`) | متبادل ورک فلو |
| :--- | :--- | :--- |
| **URL-سے-Markdown اور کرالنگ** | ایک لوکل Rust بائنری، کوئی کریڈٹ فیس نہیں، Docker کی ضرورت نہیں | ہوسٹڈ APIs (مثلاً Firecrawl) لوکل ایگزیکیوشن کی جگہ منظم کلاؤڈ قطاریں استعمال کرتی ہیں |
| **ایجنٹ سرچ اور حوالہ جاتی ریسرچ** | بغیر کلید کے ملٹی انجن سرچ اور 4 مراحل پر مشتمل ریسرچ بریف | API پر مبنی سرچ ٹولز (مثلاً Tavily، Exa، Perplexity) منظم انڈیکس اور LLM ترکیب فراہم کرتے ہیں |
| **محفوظ صفحات کی فیچنگ** | ہلکی TLS نقل اور سینڈباکسڈ JS | ہیڈلیس براؤزرز (مثلاً Crawl4AI، Playwright) بھاری کلائنٹ ایپس کے لیے مکمل Chromium چلاتے ہیں |
| **سیلف ہوسٹڈ میٹا سرچ** | ایک ہی بائنری میں بلٹ ان انجنز اور اختیاری کسٹم SearXNG سپورٹ | ہوسٹڈ SearXNG Docker کے ذریعے ملٹی یوزر ویب UI اور Python سرور دیتا ہے |
| **Identity Lookup** | ایک کمانڈ میں ہینڈلز، ڈومینز، ٹیک اسٹیک، RDAP، CT اور IOC چیکس | مخصوص ٹولز (مثلاً Sherlock، Maigret، Findomain) انفرادی ریکن کاموں پر توجہ دیتے ہیں |
| **SEO، GEO اور AEO آڈٹس** | عوامی سگنلز سے کی ورڈ ڈسکوری، پیج آڈٹس اور ایکسیسیبلٹی چیکس | کمرشل سویٹس (مثلاً DataForSEO، Ahrefs) ملکیتی کلک اسٹریم اور بیک لنک گراف فراہم کرتے ہیں |
| **ایجنٹ اسکل سکیورٹی** | انسٹالیشن سے پہلے اسٹیٹک اسکیننگ اور ٹیمپر ڈیٹیکشن پننگ | انٹرپرائز اسکینرز (مثلاً Snyk Agent Scan، SkillSpector) پالیسی ڈیش بورڈز کے ساتھ جڑتے ہیں |
<!-- sanitize:comparison-end -->

---

## فوری انسٹالیشن اور اپنے AI ایجنٹ کو منسلک کریں

### 1. CLI انسٹال کریں

**npm (Node.js ≥ 18):**

```bash
npm install -g @priaansh-gupta/beast-search && bs install
```

**macOS / Linux (Homebrew):**

```bash
brew install priaansh-gupta/search/beast-search
```

**Windows (Scoop):**

```bash
scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search
```

**Rust پری بلٹ بائنری (Cargo Binstall):**

```bash
cargo binstall bs-cli
```

**Python لانچر (بغیر Rust/Node کے):**

```bash
uvx --from beast-search-cli bs --version
```

**Docker (ریڈ اونلی کنٹینر):**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. اپنی AI کوڈنگ IDE منسلک کریں

دیگر MCP سرورز کو چھیڑے بغیر انسٹال کردہ کلائنٹس کنفیگر کرنے کے لیے `bs install` (یا `bs install --dry-run`) چلائیں۔ کسی بھی وقت `bs uninstall` سے ہٹا دیں۔

<!-- sanitize:comparison-start -->
| IDE / ایجنٹ | سیٹ اپ |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` پھر `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install` (انٹرایکٹو ملٹی سلیکٹ TUI) |
<!-- sanitize:comparison-end -->

### 3. 1-Tool MCP سرور (`bs_run`) چلائیں

```bash
bs mcp                                                                            # stdio: 1 tool (bs_run, 53 actions)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

ہر خرابی ایک منظم سیلف ہیلنگ اینویلپ (`code`، `message`، `retryable`، `did_you_mean`، `retry_example`، `hint`) لوٹاتی ہے تاکہ انسان اور AI ایجنٹ دونوں اگلی کوشش میں آسانی سے بحال ہو سکیں۔

---

## آرکیٹیکچر

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14 کریٹ پیور سیف-Rust ورک اسپیس آرکیٹیکچر" width="100%" />
</p>

---

## فیچر کیٹلاگ اور دستاویزات

ہر صلاحیت کے لیے ایک مکمل گائیڈ **[`docs/README.md`](../../docs/README.md)** (`68` Markdown دستاویزات) میں موجود ہے:

| زمرہ | گائیڈز | اہم ورک فلوز |
| :--- | :---: | :--- |
| **بنیادی ویب، ریسرچ اور کنفیگ** | `12` | ویب سرچ، اسٹیلتھ فیچ، Markdown ایکسٹریکشن، سائٹ کرال و میپ، بیچ DAGs، ورک فلو ریسیپیز (`recipes/*.json`)، ڈیپ ریسرچ، کسٹم اوورلیز، SDKs |
| **ڈیولپر، سکیورٹی اور ڈیزائن** | `11` | لائیو ڈوکس، git آرکیٹیکچر، پیکیج آڈٹس، اسکل سکیورٹی، Identity Lookup، SEO/GEO/AEO آڈٹس، ڈیزائن سسٹمز، UI، فونٹس، رنگ، APIs اور فری ٹیئرز |
| **ڈیٹا، مارکیٹس، کامرس اور ڈسکوری** | `31` | شاپنگ و کوپن، Lead Finder (`prospects`)، قانونی تلاش (`legal`)، صارفین کا تحفظ (`safety`)، عالمی مارکیٹس (`markets` #53)، ملازمتیں، اسٹارٹ اپس، انویسٹرز، گرانٹس، اسپانسرز، یونیورسٹیاں و اسکالرشپس، سفر و ویزا، پیپرز، کتب، پیٹنٹس، ڈیٹاسیٹس، خبریں، کمیونٹیز، میوزک و SFX، میڈیا، میپس اور سوشل پلیٹ فارمز |
| **لوکل فائلیں، MCP، آپریشنز اور پلیٹ فارم** | `14` | ریڈ اونلی فائل انٹیل، واچ، AI سیشنز، 1-tool `bs_run` MCP، یونیفائیڈ اسکل (`1` + `7` refs)، انسٹالر، بینچ مارکس، سیلف اپ ڈیٹ، شیل، [`auth`](../../docs/auth.md)، [`analytics`](../../docs/analytics.md)، [`hooks`](../../docs/hooks.md)، [`runtime`](../../docs/runtime.md)، [`monitoring`](../../docs/monitoring.md) |

---

## SDKs اور پیکیجز

| ایکوسسٹم | پیکیج | بہترین استعمال |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.0"` ([گائیڈ](../../docs/sdk.md)) | نیٹو ٹائپڈ بلڈرز، ہکس، SSRF-محفوظ ویب ہکس یا براہِ راست کریٹ ایمبیڈنگ |
| **Python** | [`beast-search`](../../sdk/python/) (`pip install beast-search`) | ٹائپڈ AI پائپ لائنز اور ڈیٹا ورک فلوز |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/) (`uvx --from beast-search-cli bs`) | SHA-256 تصدیق شدہ بائنری لانچر (بغیر Rust/Node کے) |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/) (`npm install @priaansh-gupta/beast-search-sdk`) | Node.js سروسز، ویب ایپس اور ایجنٹ ٹول چینز کے لیے زیرو-ڈیپ ESM SDK |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.0) | ہلکی بیک اینڈ سروسز جو لوکل `bs` CLI کو ریپ کرتی ہیں |
| **npm CLI** | `@priaansh-gupta/beast-search` | خودکار SHA-256 بائنری تصدیق کے ساتھ فوری انسٹال (Rust ٹول چین ضروری نہیں) |

---

## سکیورٹی، پرائیویسی اور لائسنس

- **میموری اور ڈیپینڈنسی سکیورٹی:** تمام `14` ورک اسپیس کریٹس اور `bs-cli/src/main.rs` میں `#![forbid(unsafe_code)]` (`0` `unsafe {` بلاکس)؛ `cargo audit` **`0` کمزوریاں**، `cargo deny` exit `0` (دیکھیں [`SECURITY.md`](../../SECURITY.md))۔
- **Fail-Closed ڈیفالٹس:** ہر لوکل پاتھ MCP ایکشن میں `allow_local_roots = []` کے ساتھ فی ٹول `batch` ٹینٹ بلاکنگ؛ fail-closed `bs auth` OS کی رِنگ (`KEYRING_UNAVAILABLE` جب تک واضح `--accept-tos --allow-plaintext-auth-file` نہ دیا جائے)۔
- **SSRF اور DNS پننگ:** غیر HTTP(S) اسکیمز، کریڈینشلز، `localhost`، پرائیویٹ/لوپ بیک/لنک لوکل/CGNAT/ULA IPv4 و IPv6، NAT64 اور 6to4 کو مسترد کرتا ہے؛ مصدقہ IPs کو پن کرتا ہے اور ہر ری ڈائریکٹ کو دوبارہ چیک کرتا ہے (`MAX_REDIRECTS = 5`)۔
- **آف لائن QuickJS-NG سینڈباکس:** `16 MiB` ہیپ، `256 KiB` اسٹیک، `5s` انٹرپٹ؛ فائل سسٹم، نیٹ ورک، پراسیس یا انوائرمنٹ تک کوئی رسائی نہیں۔
- **اینٹی اسپوفنگ آفیشل ویزا گارڈ:** `bs visas` پورٹلز کو مصدقہ سرکاری ڈومینز تک محدود رکھتا ہے اور پرانی ہارڈ کوڈ شدہ فیسوں سے گریز کرتا ہے۔
- **لائسنس:** **[`AGPL-3.0-only`](../../LICENSE)** کے تحت شائع شدہ۔ جو ادارے `AGPL-3.0-only` اختیار نہیں کر سکتے ان کے لیے **کمرشل ڈوئل لائسنس** دستیاب ہے (دیکھیں [`CLA.md`](../../CLA.md))۔

---

[تعاون کریں](../../CONTRIBUTING.md) · [ضابطہ اخلاق](../../CODE_OF_CONDUCT.md) · [گورننس](../../GOVERNANCE.md) · [مینٹینرز](../../MAINTAINERS.md) · [سکیورٹی پالیسی](../../SECURITY.md) · [ایکسیسیبلٹی](../../ACCESSIBILITY.md) · [اپ گریڈنگ](../../UPGRADING.md) · [FAQ](../FAQ/ur.md) · [چینج لاگ](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLM انڈیکس](../../llms.txt) · [مکمل LLM حوالہ](../../llms-full.txt)
