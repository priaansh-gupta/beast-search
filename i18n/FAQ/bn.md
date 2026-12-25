# Beast Search (`bs`) সাধারণ প্রশ্নোত্তর (FAQ)

Beast Search (`bs`) `v0.4.0` ব্যবহারকারী ডেভেলপার, টিম এবং AI এজেন্টদের জন্য সরাসরি, উত্তর-ভিত্তিক রেফারেন্স।

ফিরে যান: [README.md](../README/bn.md) · [ডকস ইনডেক্স](../../docs/README.md) · [ফিচারসমূহ](../../FEATURES.md) · [বেঞ্চমার্ক](../../BENCHMARKS.md) · [ইনস্টলেশন](../../INSTALLATION.md)

---

## 1. ইনস্টল ও রানটাইম

### কীভাবে `npx`, `npm`, `cargo` বা Docker দিয়ে Beast Search (`bs`) ইনস্টল করব?

সাথে সাথে চালু করতে ও ইন্টার‍্যাক্টিভ `bs install` উইজার্ড খুলতে `npx @priaansh-gupta/beast-search` (Node.js 18+) চালান। এছাড়া `npm install -g @priaansh-gupta/beast-search` দিয়ে গ্লোবালি ইনস্টল, `cargo install bs-cli` (Rust 1.98+) দিয়ে বিল্ড, GitHub Releases থেকে স্ট্যাটিক আর্কাইভ ডাউনলোড অথবা `ghcr.io/priaansh-gupta/beast-search:latest` চালাতে পারেন। দেখুন [INSTALLATION.md](../../INSTALLATION.md)।

### `bs` চালানোর জন্য কি Python, Node.js, Deno, Docker বা Chromium লাগে?

না। কম্পাইল করা `bs` বাইনারি সম্পূর্ণ স্বয়ংসম্পূর্ণ এবং Python, Node.js, Deno, Docker বা হেডলেস Chromium ছাড়াই চলে। এটি BoringSSL TLS ইম্পারসনেশন ও আইসোলেটেড অফলাইন QuickJS-NG স্যান্ডবক্স ব্যবহার করে।

### `bs` রিলিজ বাইনারির আকার কত এবং ওয়ার্ম স্টার্টআপ কত দ্রুত?

স্ট্রিপড Fat-LTO `bs.exe` (`v0.4.0`) বাইনারির আকার `27.774 MiB` (`29,123,072` বাইট) এবং মিডিয়ান ওয়ার্ম স্টার্টআপ `93.57 ms` (`86.45`–`130.43 ms`)।

### `bs install` কোন কোন AI কোডিং IDE ও MCP ক্লায়েন্ট স্বয়ংক্রিয়ভাবে কনফিগার করে?

Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline এবং Zed। কেবল আপনার মেশিনে পাওয়া ক্লায়েন্টগুলোই তালিকাভুক্ত হয়।

### কীভাবে পরিবর্তন প্রিভিউ করব (`--dry-run`) ও নিরাপদে আনইনস্টল করব?

ফাইল পরিবর্তন না করে প্রিভিউ দেখতে `bs install --dry-run` চালান। অন্য MCP সার্ভার অক্ষত রেখে সরাতে `bs uninstall` চালান। মিনিমাল Read-Only কনটেইনার: `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`। আপডেট যাচাই করতে `bs update --check` ও ইনস্টল করতে `bs update` ব্যবহার করুন।

---

## 2. জিরো-কী প্রতিশ্রুতি ও ঐচ্ছিক BYOK

### কোন কমান্ডগুলো API কী ছাড়াই সম্পূর্ণ বিনামূল্যে চলে?

ওয়েব মেটা-সার্চ, স্টিলথ ফেচ, এক্সট্র্যাকশন, ক্রল, ম্যাপ, 4-ধাপের ডিপ রিসার্চ, `bs shop`, `bs deals`, স্কিল সিকিউরিটি স্ক্যান, `jobs`, `bs hunter`/`bs osint`, ডেভেলপার ডকস, প্যাকেজ অডিট, `Papers, Books & Patents` (বৈধ OA), ডেটাসেট, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258টি নিউজ ফিড, `Media, Music & Sound`, `Fonts & Colors`, ডিজাইন স্পেক, `SEO`/`GEO`/`AEO`/`a11y` অডিট এবং রিড-অনলি লোকাল ফাইল ইন্টেল — সবই API কী ছাড়াই চলে।

### ঐচ্ছিক BYOK টোকেন কখন প্রয়োজন হয় এবং কীভাবে নিরাপদে দেব?

মূল সার্চ বা ফেচে BYOK কখনোই বাধ্যতামূলক নয়। কেবল কঠোর সোশ্যাল প্ল্যাটফর্ম (X, LinkedIn, Instagram, TikTok, Reddit OAuth) বা কমার্শিয়াল মিডিয়া প্রোভাইডারের (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab) জন্য ঐচ্ছিকভাবে ব্যবহার হয়। API কী কখনো চ্যাটে পেস্ট করবেন না; হোস্ট-নেটিভ মাস্কড ফিল্ড (`user_config`, `userConfig`, `variables`) বা এনভায়রনমেন্ট ভ্যারিয়েবল ব্যবহার করুন। আনসেট `${VAR}` টেমপ্লেট নিরাপদে উপেক্ষা করা হয়, `Debug` লগে সিক্রেট `[REDACTED]` হয় এবং ব্যক্তিগত ব্রাউজার প্রোফাইল কখনো পড়া হয় না। **14টি `sources/` ওভারলে** ও **OPML 2.0** ইমপোর্ট সমর্থিত — দেখুন [docs/sources.md](../../docs/sources.md)।

---

## 3. MCP মোড, কনটেক্সট বাজেট ও `ErrorEnvelope`

- `--mode lean` *(ডিফল্ট)*: `search` ও `fetch` (`2` টুল, `1,033` RPC অক্ষর, `~247` টোকেন)।
- `--mode discover`: **45**টি টুলের ওপর মেটা-রাউটার (`search_tools` ও `call_tool`, `1,022` RPC অক্ষর, `~235` টোকেন, `-96.3%`)।
- `--mode full --compact-schemas`: একসাথে সব **45**টি টুল (`12,952` RPC অক্ষর, `~3,218` টোকেন, `-49.7%`)।
- `--mode full`: পূর্ণ **45**-টুল ক্যাটালগ (`25,680` RPC অক্ষর)।
- `--mode custom --tools <list>`: নির্দিষ্ট টুলের অনুমোদিত তালিকা।

HTTP মোড: `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080` (`1 MiB` বডি সীমা, `120` রিকোয়েস্ট/`60` সেকেন্ড)। বড় আউটপুট স্পিল ফাইলে (`MAX_SPILL_FILE_BYTES = 8 MiB`) সংরক্ষিত হয়। ত্রুটির সময় `isError: true`-সহ সেলফ-হিলিং `ErrorEnvelope` (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) ফেরত আসে। টোকেন বাঁচাতে `--text-only`, `--max-chars`, `--budget-tokens` এবং `--wrap-untrusted` ব্যবহার করুন।

---

## 4. ওয়েব সার্চ ও বট-সুরক্ষিত ফেচ

`bs search` DuckDuckGo, Bing, Yahoo, Startpage, Mojeek, Wikipedia ও ঐচ্ছিক `BS_SEARXNG_URL` থেকে RRF (`k=60`) দিয়ে ফলাফল যুক্ত করে। `v0.4.0`-এ লাইভ সার্চ বেঞ্চমার্ক: **`29 / 30` (`96.67%`)**, মিডিয়ান `0.7565 s`, p95 `1.3159 s`, `20.57 MiB` RSS। `bs fetch` BoringSSL TLS পার্সোনা, SHA-256 PoW সলভার ও অফলাইন QuickJS-NG স্যান্ডবক্স (`16 MiB` হিপ, `256 KiB` স্ট্যাক, `5 s` টাইমআউট) ব্যবহার করে। বট-সুরক্ষিত ফেচ: **`44 / 61` (`72.13%`)** (Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`)। সব রিকোয়েস্টে SSRF গার্ড, DNS পিনিং ও রিডাইরেক্ট যাচাই (`MAX_REDIRECTS = 5`) কার্যকর থাকে।

---

## 5. ডিপ রিসার্চ ও 4-ধাপের রাউটার

`bs research` কোনো LLM API ছাড়াই Rust-এ 4 ধাপে কাজ করে: (1) ইনটেন্ট ও পরিকল্পনা, (2) সমান্তরাল সার্চ ও ফেচ, (3) MinHash ডিডুপ্লিকেশন, MMR ও 2-হপ এক্সপ্যানশন, (4) ইনলাইন `[1]..[N]` সাইটেশনসহ সংশ্লেষণ। এতে `ResearchIntent`, `FreshnessWindow` (`24h..5y`), `score_with_confidence`, `FallbackMeta`, `--depth` ও `--budget-tokens` রয়েছে। স্বাধীন কুয়েরির জন্য `bs search-batch` এবং `32`টি পর্যন্ত নির্ভরশীল ধাপের জন্য `bs batch` ব্যবহার করুন।

---

## 6. ঐচ্ছিক লোকাল AI সাইডকার (`Vision, OCR & Embeddings`)

`bs` বাইনারিতে **কোনো মডেল ওয়েট বান্ডেল করা নেই** এবং `local_ai.tier` ডিফল্টভাবে `off`। 14টি ক্রেটের কোনোটিতেই C FFI নেই। ঐচ্ছিক CPU-only `compact_stt` 7টি ভাষা (`en`, `es`, `fr`, `de`, `it`, `pt`, `nl`) সমর্থন করে। সাইডকার ছাড়াই সব মূল ফিচার ও 43টি MCP টুল 100% কার্যকর।

---

## 7. স্কিল নিরাপত্তা ও সাপ্লাই-চেইন পিনিং

`bs skill-search` কোড না চালিয়েই প্রম্পট ইনজেকশন (`PI-001..003`), Unicode স্মাগলিং (`UNI-001..004`), সিক্রেট এক্সফিলট্রেশন (`EXFIL-001..003`), বিপজ্জনক EXEC (`EXEC-001..005`), MCP টুল পয়জনিং (`MCP-001..004`), টাইপোস্কোয়াটিং ও SPDX সমস্যা (`SUP-001..003`) শনাক্ত করে (`0..=100` স্কোর: `Safe`/`Caution`/`DoNotInstall`)। রাগ-পুল ঠেকাতে `--pin` ও `--verify-pin` (SHA-256) ব্যবহার করুন। জিপ সীমা `16 MiB`। দেখুন [docs/skill-search.md](../../docs/skill-search.md)।

---

## 8. চাকরি, 9. `Identity Lookup`, ও 10. শিক্ষা/ভিসা/পেপার

- `bs jobs`: 10টি ATS API জুড়ে 533 নিয়োগকর্তা, 8টি লাইভ রিমোট ফিড, 109টি আঞ্চলিক বোর্ড এবং জিরো-কুকি LinkedIn Guest Jobs। দেখুন [docs/jobs.md](../../docs/jobs.md)।
- `bs hunter` (`bs osint`): **480 হ্যান্ডেল সিগনেচার**, **60 Wappalyzer-কম্প্যাটিবল টেক ফিঙ্গারপ্রিন্ট**, প্যাসিভ CT সাবডোমেইন, সফট-404 ফিল্টার, ফ্যাভিকন হ্যাশিং, IANA RDAP ও TweetFeed v1 IOC। দেখুন [docs/hunter.md](../../docs/hunter.md)।
- `bs academia` (**10 সরকারি স্টুডেন্ট ভিসা পোর্টাল**, `.ics` এক্সপোর্ট), `bs visas --country <ISO2>` (**15 সরকারি পোর্টাল**, **8 ভিসা ধরন**, অ্যান্টি-স্পুফিং গার্ড), `bs papers` (বৈধ OA), `bs books` (পাবলিক ডোমেইন/OA) এবং `bs maps` (OSM Nominatim/Overpass)।

---

## 11. স্টার্টআপ, শপিং, নিউজ, মিডিয়া ও সোশ্যাল

- `bs startups`, `bs investors` (SEC EDGAR `Form D`/`C`/`ADV`, `110 ms` রেট ক্যাপ), `bs sponsors`, `bs free` (`curated startup credits catalog`, `CC BY 4.0`), `bs shop` (বারকোড, Frankfurter FX, ফিক্সড-পয়েন্ট `Money`), `bs deals` (কুপন ফার্ম ব্লক)।
- `bs news` (**258** RSS/Atom ফিড, **32 দেশ**, OPML 2.0, Forex Factory), `bs media` (Openverse, Wikimedia, NASA, Met CC0, Iconify, Poly Haven), `bs music` (`--kind sfx` লাইসেন্স সতর্কতাসহ), `bs communities`, `bs youtube --list-tracks`, `bs reddit` (PullPush/Arctic Shift)।
- `bs x`, `bs linkedin`, `bs insta`, `bs facebook`, `bs tiktok`: পাবলিক এন্ডপয়েন্ট ও ডোমেইন-যাচাইকৃত `site:` ডর্ক; ভারতে TikTok ISP-ব্লকড হিসেবে চিহ্নিত হয়।

---

## 14. ডেভেলপার, ডিজাইন, লোকাল ফাইল ও লাইসেন্স

- `bs git` (`--arch`, `--advise`), `bs docs` (`--llms`, `--diff`, `--stackoverflow`), `bs pkg` (**12 রেজিস্ট্রি**, OSV, `--upgrade-plan`), `bs design`, `bs ui` (**156 UI লাইব্রেরি**), `bs fonts` (**113 + 1,700+** Fontsource), `bs colors` (`32 MiB` PNG গার্ড, WCAG/APCA), `bs audit` (125+ SEO/GEO/AEO নিয়ম, `--keywords`, `--a11y`)।
- `bs local` (`bs find`): **100% রিড-অনলি** ও MCP-তে fail-closed; সংবেদনশীল পাথ (`.git`, `.ssh`, `.env*`) ব্লক করে; `--sessions` 9টি AI কোডিং টুল অনুসন্ধান করে (`20,000` ফাইল সীমা)। দেখুন [docs/local.md](../../docs/local.md)।
- লাইসেন্স: **`AGPL-3.0-only`** ([LICENSE](../../LICENSE)); বাণিজ্যিক ডুয়াল লাইসেন্স উপলব্ধ ([CLA.md](../../CLA.md)); `CC BY 4.0` অ্যাট্রিবিউশন [NOTICE](../../NOTICE)-এ। SDK: Rust, Python, TypeScript, Go। 14টি ক্রেটে `#![forbid(unsafe_code)]`, `0` CVE।

---

## 17. তুলনামূলক সারসংক্ষেপ

- **Firecrawl:** ক্লাউড API/Docker বনাম লোকাল `27.774 MiB` Rust বাইনারি (`AGPL-3.0-only`)।
- **Tavily / Exa / Perplexity:** হোস্টেড API/LLM বনাম জিরো-কী মেটা-সার্চ (`k=60`) ও 4-ধাপের সাইটেড রাউটার।
- **Crawl4AI / Playwright:** Python/Node + Chromium বনাম BoringSSL TLS ও অফলাইন QuickJS-NG (`41.42 MiB` RSS)।
- **SearXNG:** Docker/Python সার্ভার বনাম স্ট্যাটিক বাইনারি (ঐচ্ছিক `BS_SEARXNG_URL`)।
- **Sherlock / Maigret / Findomain:** পৃথক টুল বনাম সমন্বিত `bs hunter` (`480` হ্যান্ডেল, `60` ফিঙ্গারপ্রিন্ট)।
- **DataForSEO / Ahrefs:** পেইড ব্যাকলিংক ডেটাবেস বনাম ফ্রি 4-সিগন্যাল `bs audit --keywords`।
- **Snyk Agent Scan / SkillSpector:** বাহ্যিক স্ক্যানার বনাম বিল্ট-ইন `bs skill-search` (`0..=100` স্কোর, SHA-256 `--pin`)।
