# Beast Search (`bs`) اکثر پوچھے جانے والے سوالات (FAQ)

Beast Search (`bs`) `v0.4.0` استعمال کرنے والے ڈیولپرز، ٹیموں اور AI ایجنٹس کے لیے براہِ راست اور جامع حوالہ۔

واپس: [README.md](../README/ur.md) · [دستاویزات انڈیکس](../../docs/README.md) · [خصوصیات](../../FEATURES.md) · [بینچ مارکس](../../BENCHMARKS.md) · [انسٹالیشن](../../INSTALLATION.md)

---

## 1. انسٹالیشن اور رن ٹائم

### `npx`، `npm`، `cargo` یا Docker کے ساتھ Beast Search (`bs`) کیسے انسٹال کروں؟

فوری شروع کرنے اور انٹرایکٹو `bs install` وزرڈ کھولنے کے لیے `npx @priaansh-gupta/beast-search` (Node.js 18+) چلائیں۔ آپ `npm install -g @priaansh-gupta/beast-search` سے گلوبل انسٹال، `cargo install bs-cli` (Rust 1.98+) سے بلڈ، GitHub Releases سے اسٹ্যাটک آرکائیو ڈاؤن لوڈ یا `ghcr.io/priaansh-gupta/beast-search:latest` بھی چلا سکتے ہیں۔ دیکھیں [INSTALLATION.md](../../INSTALLATION.md)۔

### کیا `bs` کو رن ٹائم پر Python، Node.js، Deno، Docker یا Chromium درکار ہے؟

نہیں۔ کمپائل کی گئی `bs` بائنری خود مختار ہے اور Python، Node.js، Deno، Docker یا ہیڈلیس Chromium کے بغیر چلتی ہے۔ یہ BoringSSL TLS نقل اور الگ تھلگ آف لائن QuickJS-NG سینڈباکس استعمال کرتی ہے۔

### `bs` ریلیز بائنری کا سائز اور وارم اسٹارٹ اپ کتنا ہے؟

اسٹرپڈ Fat-LTO `bs.exe` (`v0.4.0`) کا سائز `27.774 MiB` (`29,123,072` بائٹس) اور میڈین وارم اسٹارٹ اپ `93.57 ms` (`86.45`–`130.43 ms`) ہے۔

### `bs install` کن AI کوڈنگ IDEs اور MCP کلائنٹس کو خودکار طور پر کنفیگر کرتا ہے؟

Google Antigravity، Claude Code، Claude Desktop، OpenAI Codex CLI، Cursor، OpenCode، VS Code Copilot، Gemini CLI، Windsurf، Cline اور Zed۔ صرف آپ کی مشین پر موجود کلائنٹس ہی دکھائے جاتے ہیں۔

### تبدیلیوں کا پیش نظارہ (`--dry-run`) اور محفوظ اَن انسٹال کیسے کروں؟

بغیر فائلیں لکھے پیش نظارہ دیکھنے کے لیے `bs install --dry-run` چلائیں۔ دیگر MCP سرورز کو محفوظ رکھتے ہوئے ہٹانے کے لیے `bs uninstall` استعمال کریں۔ ریڈ اونلی کنٹینر: `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`۔ اپ ڈیٹ چیک کے لیے `bs update --check` اور اپ گریڈ کے لیے `bs update` چلائیں۔

---

## 2. زیرو-کی وعدہ اور اختیاری BYOK

### کون سی کمانڈز بغیر API کلید کے مکمل طور پر مفت چلتی ہیں؟

ویب میٹا سرچ، اسٹیلتھ فیچ، ایکسٹریکشن، کرال، میپ، 4 مراحل کی ڈیپ ریسرچ، `bs shop`، `bs deals`، اسکل سکیورٹی اسکین، `jobs`، `bs hunter`/`bs osint`، ڈیولپر ڈوکس، پیکیج آڈٹ، `Papers, Books & Patents` (قانونی OA)، ڈیٹاسیٹس، `Universities & Scholarships`، `Travel, Visas & Maps`، `Startups, Investors & Grants`، `Events, Vendors & Sponsors`، 258 نیوز فیڈز، `Media, Music & Sound`، `Fonts & Colors`، ڈیزائن اسپیکس، `SEO`/`GEO`/`AEO`/`a11y` آڈٹس اور ریڈ اونلی لوکل فائل انٹیل سب بغیر API کلید کے کام کرتے ہیں۔

### اختیاری BYOK ٹوکن کب درکار ہوتے ہیں اور انہیں محفوظ کیسے رکھوں؟

بنیادی سرچ یا فیچ کے لیے BYOK کبھی لازمی نہیں۔ یہ صرف سخت سوشل پلیٹ فارمز (X، LinkedIn، Instagram، TikTok، Reddit OAuth) یا کمرشل میڈیا فراہم کنندگان (Unsplash، Pexels، Pixabay، Freesound، Tenor، Giphy، Sketchfab) کے لیے اختیاری طور پر درکار ہوتے ہیں۔ چاٹ میں کبھی API کلیدیں نہ پیسٹ کریں؛ ہوسٹ نیٹو ماسکڈ فیلڈز (`user_config`، `userConfig`، `variables`) یا انوائرمنٹ ویری ایبلز استعمال کریں۔ غیر مقررہ `${VAR}` ٹیمپلیٹس نظرانداز کر دیے جاتے ہیں، `Debug` لاگز میں سیکرٹس `[REDACTED]` ہو جاتے ہیں اور ذاتی براؤزر پروفائلز کبھی نہیں پڑھے جاتے۔ **14 `sources/` اوورلیز** اور **OPML 2.0** امپورٹ دستیاب ہے — دیکھیں [docs/sources.md](../../docs/sources.md)۔

---

## 3. MCP موڈز، کانٹیکسٹ بجٹ اور `ErrorEnvelope`

- `--mode lean` *(ڈیفالٹ)*: `search` اور `fetch` (`2` ٹولز، `1,033` RPC کریکٹرز، `~247` ٹوکنز)۔
- `--mode discover`: تمام **45** ٹولز پر میٹا راؤٹر (`search_tools` اور `call_tool`، `1,022` RPC کریکٹرز، `~235` ٹوکنز، `-96.3%`)۔
- `--mode full --compact-schemas`: تمام **45** ٹولز کمپریسڈ (`12,952` RPC کریکٹرز، `~3,218` ٹوکنز، `-49.7%`)۔
- `--mode full`: مکمل **45** ٹول کیٹلاگ (`25,680` RPC کریکٹرز)۔
- `--mode custom --tools <list>`: صرف منتخب ٹولز کی اجازت۔

HTTP موڈ: `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080` (`1 MiB` باڈی حد، `120` درخواستیں/`60` سیکنڈ)۔ بڑے آؤٹ پٹ اسپل فائل (`MAX_SPILL_FILE_BYTES = 8 MiB`) میں محفوظ ہوتے ہیں۔ خرابی کی صورت میں `isError: true` کے ساتھ سیلف ہیلنگ `ErrorEnvelope` (`code`، `message`، `retryable`، `did_you_mean`، `retry_example`، `hint`) لوٹتا ہے۔ ٹوکن بچانے کے لیے `--text-only`، `--max-chars`، `--budget-tokens` اور `--wrap-untrusted` استعمال کریں۔

---

## 4. ویب سرچ اور بوٹ پروٹیکٹڈ فیچ

`bs search` DuckDuckGo، Bing، Yahoo، Startpage، Mojeek، Wikipedia اور اختیاری `BS_SEARXNG_URL` کے نتائج کو RRF (`k=60`) سے یکجا کرتا ہے۔ `v0.4.0` لائیو سرچ بینچ مارک: **`29 / 30` (`96.67%`)**، میڈین `0.7565 s`، p95 `1.3159 s`، `20.57 MiB` RSS۔ `bs fetch` BoringSSL TLS پرسوناز، SHA-256 PoW سالور اور آف لائن QuickJS-NG سینڈباکس (`16 MiB` ہیپ، `256 KiB` اسٹیک، `5 s` ٹائم آؤٹ) استعمال کرتا ہے۔ بوٹ پروٹیکٹڈ فیچ: **`44 / 61` (`72.13%`)** (Akamai `8/8`، PerimeterX `6/6`، AWS WAF `3/3`، Anubis `3/3`، In-house `7/8`، Kasada `2/3`، Cloudflare `10/16`، DataDome `5/11`، Imperva `0/2`، Fastly `0/1`)۔ تمام درخواستوں پر SSRF گارڈ، DNS پننگ اور ری ڈائریکٹ تصدیق (`MAX_REDIRECTS = 5`) لاگو رہتی ہے۔

---

## 5. ڈیپ ریسرچ اور 4 مراحل کا راؤٹر

`bs research` بغیر کسی LLM API کے Rust میں 4 مراحل چلاتا ہے: (1) مقصد کی درجہ بندی اور منصوبہ بندی، (2) متوازی سرچ اور فیچ، (3) MinHash ڈیڈوپلیکیشن، MMR اور 2-hop ایکسپینشن، (4) ان لائن `[1]..[N]` حوالوں کے ساتھ ترکیب۔ اس میں `ResearchIntent`، `FreshnessWindow` (`24h..5y`)، `score_with_confidence`، `FallbackMeta`، `--depth` اور `--budget-tokens` شامل ہیں۔ آزاد کوئریز کے لیے `bs search-batch` اور `32` تک منحصر مراحل کے لیے `bs batch` استعمال کریں۔

---

## 6. اختیاری لوکل AI سائیڈ کارز (`Vision, OCR & Embeddings`)

`bs` بائنری میں **کوئی ماڈل ویٹس بنڈل نہیں ہیں** اور `local_ai.tier` ڈیفالٹ طور پر `off` ہے۔ 14 کریٹس میں سے کسی میں بھی C FFI نہیں۔ اختیاری CPU-only `compact_stt` 7 زبانوں (`en`، `es`، `fr`، `de`، `it`، `pt`، `nl`) کو سپورٹ کرتا ہے۔ سائیڈ کارز کے بغیر بھی تمام بنیادی خصوصیات اور 45 MCP ٹولز 100% فعال ہیں۔

---

## 7. اسکل سکیورٹی اور سپلائی چین پننگ

`bs skill-search` کوڈ چلائے بغیر پرامپٹ انجیکشن (`PI-001..003`)، Unicode اسمگلنگ (`UNI-001..004`)، سیکرٹ ایکسفلٹریشن (`EXFIL-001..003`)، خطرناک EXEC (`EXEC-001..005`)، MCP ٹول پوائزننگ (`MCP-001..004`)، ٹائپو اسکواٹنگ اور SPDX مسائل (`SUP-001..003`) پکڑتا ہے (`0..=100` اسکور: `Safe`/`Caution`/`DoNotInstall`)۔ رگ پل سے بچاؤ کے لیے `--pin` اور `--verify-pin` (SHA-256) استعمال کریں۔ زپ حد `16 MiB` ہے۔ دیکھیں [docs/skill-search.md](../../docs/skill-search.md)۔

---

## 8. ملازمتیں، 9. `Identity Lookup` اور 10. تعلیم/ویزا/پیپرز

- `bs jobs`: 10 ATS APIs پر 533 آجر، 8 لائیو ریموٹ فیڈز، 109 علاقائی بورڈز اور زیرو کوکی LinkedIn Guest Jobs۔ دیکھیں [docs/jobs.md](../../docs/jobs.md)۔
- `bs hunter` (`bs osint`): **480 ہینڈل سگنیچرز**، **60 Wappalyzer-مطابق ٹیک فنگر پرنٹس**، پیسو CT سب ڈومینز، سوفٹ-404 فلٹر، فیو آئیکن ہیشنگ، IANA RDAP اور TweetFeed v1 IOC۔ دیکھیں [docs/hunter.md](../../docs/hunter.md)۔
- `bs academia` (**10 سرکاری اسٹوڈنٹ ویزا پورٹلز**، `.ics` ایکسپورٹ)، `bs visas --country <ISO2>` (**15 سرکاری پورٹلز**، **8 ویزا اقسام**، اینٹی اسپوفنگ گارڈ)، `bs papers` (قانونی OA)، `bs books` (پبلک ڈومین/OA) اور `bs maps` (OSM Nominatim/Overpass)۔

---

## 11. اسٹارٹ اپس، شاپنگ، خبریں، میڈیا اور سوشل

- `bs startups`، `bs investors` (SEC EDGAR `Form D`/`C`/`ADV`، `110 ms` ریٹ کیپ)، `bs sponsors`، `bs free` (`curated startup credits catalog`، `CC BY 4.0`)، `bs shop` (بارکوڈ، Frankfurter FX، فکسڈ پوائنٹ `Money`)، `bs deals` (کوپن فارمز بلاک)۔
- `bs news` (**258** RSS/Atom فیڈز، **32 ممالک**، OPML 2.0، Forex Factory)، `bs media` (Openverse، Wikimedia، NASA، Met CC0، Iconify، Poly Haven)، `bs music` (`--kind sfx` لائسنس انتباہات کے ساتھ)، `bs communities`، `bs youtube --list-tracks`، `bs reddit` (PullPush/Arctic Shift)۔
- `bs x`، `bs linkedin`، `bs insta`، `bs facebook`، `bs tiktok`: عوامی اینڈ پوائنٹس اور ڈومین تصدیق شدہ `site:` ڈورکس؛ بھارت میں TikTok ISP بلاکڈ کے طور پر شناخت ہوتا ہے۔

---

## 14. ڈیولپر، ڈیزائن، لوکل فائلیں اور لائسنس

- `bs git` (`--arch`، `--advise`)، `bs docs` (`--llms`، `--diff`، `--stackoverflow`)، `bs pkg` (**12 رجسٹریز**، OSV، `--upgrade-plan`)، `bs design`، `bs ui` (**156 UI لائبریریاں**)، `bs fonts` (**113 + 1,700+** Fontsource)، `bs colors` (`32 MiB` PNG گارڈ، WCAG/APCA)، `bs audit` (125+ SEO/GEO/AEO قواعد، `--keywords`، `--a11y`)۔
- `bs local` (`bs find`): **100% ریڈ اونلی** اور MCP میں fail-closed؛ حساس پاتھز (`.git`، `.ssh`، `.env*`) بلاک کرتا ہے؛ `--sessions` 9 AI کوڈنگ ٹولز میں تلاش کرتا ہے (`20,000` فائل حد)۔ دیکھیں [docs/local.md](../../docs/local.md)۔
- لائسنس: **`AGPL-3.0-only`** ([LICENSE](../../LICENSE))؛ کمرشل ڈوئل لائسنس دستیاب ہے ([CLA.md](../../CLA.md))؛ `CC BY 4.0` حوالہ جات [NOTICE](../../NOTICE) میں ہیں۔ SDKs: Rust، Python، TypeScript، Go۔ تمام 14 کریٹس میں `#![forbid(unsafe_code)]` اور `0` CVE ہیں۔

---

## 17. موازنہ کا خلاصہ

- **Firecrawl:** کلاؤڈ API/Docker بمقابلہ لوکل `27.774 MiB` Rust بائنری (`AGPL-3.0-only`)۔
- **Tavily / Exa / Perplexity:** ہوسٹڈ API/LLM بمقابلہ زیرو-کی میٹا سرچ (`k=60`) اور 4 مراحل کا حوالہ جاتی راؤٹر۔
- **Crawl4AI / Playwright:** Python/Node + Chromium بمقابلہ BoringSSL TLS اور آف لائن QuickJS-NG (`41.42 MiB` RSS)۔
- **SearXNG:** Docker/Python سرور بمقابلہ اسٹ্যাটک بائنری (اختیاری `BS_SEARXNG_URL`)۔
- **Sherlock / Maigret / Findomain:** علیحدہ ٹولز بمقابلہ یکجا `bs hunter` (`480` ہینڈلز، `60` فنگر پرنٹس)۔
- **DataForSEO / Ahrefs:** پیڈ بیک لنک ڈیٹا بیس بمقابلہ مفت 4 سگنل `bs audit --keywords`۔
- **Snyk Agent Scan / SkillSpector:** بیرونی اسکینرز بمقابلہ بلٹ ان `bs skill-search` (`0..=100` اسکور، SHA-256 `--pin`)۔
