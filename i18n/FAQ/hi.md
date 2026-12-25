# Beast Search (`bs`) अक्सर पूछे जाने वाले प्रश्न (FAQ)

Beast Search (`bs`) `v0.4.0` का उपयोग करने वाले डेवलपर्स, टीमों और AI एजेंट्स के लिए सीधा, उत्तर-प्रथम संदर्भ।

वापस जाएँ: [README.md](../README/hi.md) · [दस्तावेज़ सूचकांक](../../docs/README.md) · [फ़ीचर्स](../../FEATURES.md) · [बेंचमार्क](../../BENCHMARKS.md) · [इंस्टॉलेशन](../../INSTALLATION.md)

---

## 1. इंस्टॉल और रनटाइम

### `npx`, `npm`, `cargo` या Docker से Beast Search (`bs`) कैसे इंस्टॉल करें?

तुरंत शुरू करने और इंटरैक्टिव `bs install` विज़ार्ड खोलने के लिए `npx @priaansh-gupta/beast-search` (Node.js 18+) चलाएँ। आप `npm install -g @priaansh-gupta/beast-search` से ग्लोबल इंस्टॉल कर सकते हैं, `cargo install bs-cli` (Rust 1.98+) से सोर्स से बना सकते हैं, GitHub Releases से स्टैटिक आर्काइव डाउनलोड कर सकते हैं या `ghcr.io/priaansh-gupta/beast-search:latest` चला सकते हैं। देखें [INSTALLATION.md](../../INSTALLATION.md)।

### क्या रनटाइम पर `bs` को Python, Node.js, Deno, Docker या Chromium की ज़रूरत है?

नहीं। कंपाइल किया गया `bs` बाइनरी पूरी तरह स्वतंत्र है। यह भारी ब्राउज़र के बजाय BoringSSL TLS इम्परसनेशन और ऑफ़लाइन QuickJS-NG सैंडबॉक्स का उपयोग करता है।

### `bs` रिलीज़ बाइनरी का आकार और वॉर्म स्टार्टअप गति कितनी है?

स्ट्रिप्ड Fat-LTO `bs.exe` (`v0.4.0`) बाइनरी `27.774 MiB` (`29,123,072` बाइट्स) का है और इसका माध्यिका वॉर्म स्टार्टअप `93.57 ms` (`86.45`–`130.43 ms`) है।

### `bs install` किन AI कोडिंग IDE और MCP क्लाइंट्स को स्वचालित रूप से कॉन्फ़िगर करता है?

यह Google Antigravity, Claude Code, Claude Desktop, OpenAI Codex CLI, Cursor, OpenCode, VS Code Copilot, Gemini CLI, Windsurf, Cline और Zed का पता लगाकर कॉन्फ़िगर करता है।

### `bs install --dry-run` और `bs uninstall` कैसे काम करते हैं?

`bs install --dry-run` बिना कोई फ़ाइल लिखे सटीक MCP कॉन्फ़िग परिवर्तन दिखाता है। `bs uninstall` अन्य MCP सर्वरों को छेड़े बिना केवल `beast-search` प्रविष्टि हटाता है।

### `bs mcp` का न्यूनतम रीड-ओनली GHCR कंटेनर कैसे चलाएँ?

`docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` चलाएँ (सभी 43 टूल्स की प्रगतिशील खोज के लिए `--mode discover` जोड़ें)।

### `bs update --check` से अपडेट कैसे जाँचें?

नवीनतम टैग व चेकसम देखने के लिए `bs update --check` और सत्यापित रिलीज़ से अपडेट करने के लिए `bs update` चलाएँ।

---

## 2. ज़ीरो-की वादा और वैकल्पिक BYOK

### कौन से कमांड बिना किसी API की के पूरी तरह मुफ़्त चलते हैं?

कोर वेब मेटा-सर्च, स्टेल्थ फ़ेच, एक्सट्रैक्शन, क्रॉलिंग, मैपिंग, 4-स्टेज डीप रिसर्च, `Shopping & Coupons` (`bs shop`, `bs deals`), स्किल सुरक्षा स्कैन, `jobs`, `Identity Lookup` (`bs hunter`/`bs osint`), लाइव डॉक्स, पैकेज एडवाइज़री, `Papers, Books & Patents` (वैध OA), डेटासेट, `Universities & Scholarships`, `Travel, Visas & Maps`, `Startups, Investors & Grants`, `Events, Vendors & Sponsors`, 258 न्यूज़ फ़ीड, `Media, Music & Sound`, `Fonts & Colors`, डिज़ाइन स्पेक्स, `SEO`/`GEO`/`AEO`/`a11y` ऑडिट और रीड-ओनली लोकल फ़ाइल इंटेल सभी ज़ीरो-की हैं।

### वैकल्पिक BYOK टोकन कब चाहिए और उन्हें सुरक्षित कैसे रखें?

कोर सर्च के लिए BYOK कभी आवश्यक नहीं है। यह केवल सख़्त सोशल प्लेटफ़ॉर्म (X, LinkedIn, Instagram, TikTok, Reddit OAuth) या वैकल्पिक कमर्शियल मीडिया (Unsplash, Pexels, Pixabay, Freesound, Tenor, Giphy, Sketchfab) के लिए उपयोगी है। इन्हें हमेशा होस्ट-नेटिव मास्क्ड फ़ील्ड (`user_config`, `userConfig`, `variables`) या लोकल एनवायरनमेंट वेरिएबल से सेट करें; चैट में कभी पेस्ट न करें। अनसेट `${...}` टेम्प्लेट अपने आप अनाम मोड में चले जाते हैं और `Debug` लॉग्स में सीक्रेट `[REDACTED]` हो जाते हैं।

---

## 3. MCP मोड्स, कॉन्टेक्स्ट बजट और `ErrorEnvelope`

- `--mode lean` *(डिफ़ॉल्ट)*: `search` और `fetch` (`2` टूल, `1,033` RPC कैरेक्टर, `~247` टोकन)।
- `--mode discover`: सभी **45** टूल्स पर डायनामिक मेटा-राउटर (`search_tools` + `call_tool`, `1,022` RPC कैरेक्टर, `~235` टोकन — `full` से **`-96.3%`** कम)।
- `--mode full --compact-schemas`: सभी **45** टूल कॉम्पैक्ट स्कीमा के साथ (`12,952` RPC कैरेक्टर, **`-49.7%`** कम)।
- `--mode full`: सभी **45** टूल (`25,680` RPC कैरेक्टर)।
- `--mode custom --tools <list>`: केवल चुनिंदा टूल्स की अनुमति।

Streamable HTTP के लिए `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080` चलाएँ (`1 MiB` बॉडी लिमिट, `120` req/`60s` प्रति IP, Bearer ऑथ)। बड़े रिस्पॉन्स लोकल स्पिल फ़ाइल (`MAX_SPILL_FILE_BYTES = 8 MiB`) में सेव होते हैं।

त्रुटि होने पर `ErrorEnvelope` (`code`, `message`, `retryable`, `did_you_mean`, `retry_example`, `hint`) एजेंट को एक ही रीट्राई में ठीक होने देता है। `--text-only`, `--max-chars`, `--budget-tokens` और `--wrap-untrusted` टोकन बचाते हैं और प्रॉम्प्ट इंजेक्शन से रक्षा करते हैं।

---

## 4. वेब सर्च और बॉट-प्रोटेक्टेड फ़ेच

- **`bs search`:** DuckDuckGo (Lite फ़ॉलबैक सहित), Bing, Yahoo, Startpage, Mojeek, Wikipedia और वैकल्पिक `BS_SEARXNG_URL` को RRF (`k=60`) से मिलाता है। सत्यापित `v0.4.0` बेंचमार्क: **`29 / 30` (`96.67%`)**, `0.7565 s` माध्यिका, `20.57 MiB` RSS।
- **`bs fetch`:** BoringSSL TLS/HTTP2 प्रीसेट, ऑफ़लाइन SHA-256 PoW सॉल्वर और आइसोलेटेड QuickJS-NG सैंडबॉक्स (`16 MiB` हीप / `256 KiB` स्टैक / `5 s` टाइमआउट) का उपयोग करता है। सत्यापित `v0.4.0` बेंचमार्क: **`44 / 61` (`72.13%`)** (Akamai `8/8`, PerimeterX `6/6`, AWS WAF `3/3`, Anubis `3/3`, In-house `7/8`, Kasada `2/3`, Cloudflare `10/16`, DataDome `5/11`, Imperva `0/2`, Fastly `0/1`)।
- **HTML पार्स (`bs_5000`):** `1.1084 ms` औसत (`37.70 ms` Python से **`34.0×`** तेज़)।
- **क्रॉल, मैप और SSRF:** `bs crawl` (`redb` स्पिल + `robots.txt`), `bs map` (`/llms.txt` + साइटमैप), DNS पिनिंग और `MAX_REDIRECTS = 5` के साथ पूर्ण SSRF सुरक्षा।

---

## 5. डीप रिसर्च, लोकल AI साइडकार और स्किल सुरक्षा

- **`bs research`:** बिना LLM API के 4-स्टेज प्योर-Rust राउटर (`ResearchIntent`, `FreshnessWindow` `24h..5y`, `score_with_confidence`, `FallbackMeta`, MinHash, MMR और इनलाइन `[1]..[N]` उद्धरण)।
- **वैकल्पिक `local_ai`:** डिफ़ॉल्ट रूप से `off`; बाइनरी में कोई मॉडल वेट नहीं।
- **`bs skill-search`:** बिना कोड चलाए स्टैटिक सुरक्षा जाँच (`PI`, `UNI`, `EXFIL`, `EXEC`, `MCP`, `SUP`), `0..=100` रिस्क स्कोर और SHA-256 `--pin` / `--verify-pin`।

---

## 6. जॉब्स, `Identity Lookup`, शिक्षा, वीज़ा और वाणिज्य

- **`bs jobs`:** 10 ATS APIs में 533 नियोक्ता, 8 लाइव रिमोट फ़ीड, 109 क्षेत्रीय बोर्ड और ज़ीरो-कुकी LinkedIn Guest Jobs।
- **`bs hunter` (`bs osint`):** **480 हैंडल सिग्नेचर**, **60 Wappalyzer फ़िंगरप्रिंट**, पैसिव CT, IANA RDAP और TweetFeed v1 IOC।
- **`bs academia` व `bs visas`:** 10 आधिकारिक छात्र वीज़ा पोर्टल, 15 आधिकारिक सरकारी इमिग्रेशन पोर्टल, 8 वीज़ा प्रकार और एंटी-स्पूफ़िंग डोमेन गार्ड।
- **`bs papers`, `bs books`, `bs maps`:** वैध OA पेपर व किताबें और OpenStreetMap Nominatim/Overpass।
- **`bs startups`, `bs investors`, `bs sponsors`, `bs free`, `bs shop`, `bs deals`:** SEC EDGAR (`110 ms` रेट कैप), OpenCollective, GitHub Sponsors, ProPublica 990, `Money` फ़िक्स्ड-पॉइंट गणित और SEO कूपन फ़ार्म ब्लॉकिंग।

---

## 7. न्यूज़, मीडिया, सोशल और डेव टूल्स

- **`bs news`:** **32 देशों** में **258** सत्यापित RSS/Atom फ़ीड, OPML 2.0 और Forex Factory कैलेंडर।
- **`bs media`, `bs music`, `bs communities`, `bs youtube`, `bs reddit`:** Wikimedia, Openverse, NASA, Iconify, Poly Haven, MusicBrainz, LRCLIB, BBC RemArc लाइसेंस चेतावनी और मल्टी-लैंग्वेज कैप्शन।
- **`bs git`, `bs docs`, `bs pkg`, `bs design`, `bs ui`, `bs fonts`, `bs colors`, `bs audit`:** 4-लेयर Personalized PageRank (`alpha=0.85`), 12 रजिस्ट्री, 156 UI लाइब्रेरी, 1,700+ Fontsource फ़ॉन्ट्स, `32 MiB` PNG गार्ड और 125+ SEO/GEO/AEO/a11y नियम।

---

## 8. लोकल फ़ाइलें, लाइसेंस और तुलना

- **`bs local`:** 100% रीड-ओनली और MCP में फेल-क्लोज़्ड (`.git`, `.ssh`, `.env*`, कीज़ ब्लॉक)। `--sessions` 9 AI कोडिंग टूल्स की लोकल लॉग्स खोजता है।
- **लाइसेंस और SDKs:** **`AGPL-3.0-only`** ([LICENSE](../../LICENSE)); कमर्शियल डुअल लाइसेंस उपलब्ध ([CLA.md](../../CLA.md))। SDKs: Rust (`bs-sdk`), Python (`sdk/python/`), TypeScript (`sdk/ts/`), Go (`sdk/go/`)।
- **सुरक्षा:** सभी 14 Rust क्रेट्स में `#![forbid(unsafe_code)]`, `0` `unsafe {` ब्लॉक, `0` CVE (`cargo-audit`)।
- **तुलना:** Firecrawl, Tavily, Exa, Perplexity, Crawl4AI, Playwright, SearXNG, Sherlock/Maigret/Findomain, DataForSEO/Ahrefs और Snyk/SkillSpector की तुलना में Beast Search एक ही `27.774 MiB` ज़ीरो-की Rust बाइनरी में सब कुछ उपलब्ध कराता है।
