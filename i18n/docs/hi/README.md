# Beast Search (`bs`) दस्तावेज़ीकरण सूचकांक

Beast Search (`bs`) एक सिंगल-बाइनरी, ज़ीरो-की Rust CLI और Model Context Protocol (MCP) सर्वर (`26.647 MiB` स्ट्रिप्ड रिलीज़ बाइनरी, `54.16 ms` मीडियन वार्म स्टार्टअप, `AGPL-3.0-only`) है, जो वेब सर्च, स्टेल्थ पेज फ़ेचिंग, स्ट्रक्चर्ड एक्सट्रैक्शन, क्रॉलिंग, रिसर्च, डेवलपर लुकअप, OSINT, डिज़ाइन टूलिंग और रीड-ओनली लोकल फ़ाइल इंटेलिजेंस के लिए बनाया गया है। हर कमांड बिना किसी आवश्यक API की, बिना हेडलेस ब्राउज़र डाउनलोड और पूर्वानुमेय JSON या Markdown आउटपुट के साथ लोकल रूप से चलता है।

## त्वरित शुरुआत

`bs` को इंस्टॉल या बिल्ड करें, फिर सीधे अपने टर्मिनल से सर्च या फ़ेच चलाएँ:

```bash
# एक साथ कई इंजनों पर मेटा-सर्च चलाएँ
bs search "rust async select" --limit 5

# किसी वेब पेज को साफ़ Markdown के रूप में फ़ेच करें
bs fetch https://example.com --format md

# अपने IDE या AI क्लाइंट में Beast Search रजिस्टर करें (पहले प्रीव्यू देखें)
bs install-mcp --dry-run
```

LLM कॉन्टेक्स्ट बजट को सुरक्षित रखने के लिए ग्लोबल कॉम्पैक्शन फ़्लैग हर कमांड पर काम करते हैं:

| फ़्लैग | उद्देश्य |
| --- | --- |
| `--text-only` | कॉम्पैक्ट टेक्स्ट आउटपुट के लिए Markdown फ़ॉर्मैटिंग और अनावश्यक फ़ील्ड हटाएँ। |
| `--max-chars <N>` | टेक्स्ट आउटपुट को `N` कैरेक्टर पर साफ़ रूप से ट्रंकेट करें (UTF-8 और कोड-फ़ेंस सुरक्षित)। |
| `--budget-tokens <N>` | टेक्स्ट आउटपुट को लगभग `N` टोकन (`~4 chars/token`) तक कॉम्पैक्ट करें। |

## Beast Search कैसे काम करता है

```mermaid
flowchart LR
    U["यूज़र CLI / AI क्लाइंट"] --> CLI["bs CLI (clap)"]
    U --> MCP["bs mcp (stdio / HTTP)"]
    CLI --> CORE["bs-core (TLS fetch + SSRF guard)"]
    MCP --> CORE
    CORE --> CHAL["bs-challenge (offline QuickJS-NG)"]
    CORE --> EXT["bs-extract (HTML to Markdown)"]
    CORE --> CACHE["PageCache (16 pages, 4 MiB, 5m TTL)"]
    CLI --> CFG["config.toml (feature toggles)"]
    MCP --> CFG
```

## सभी 56 फ़ीचर गाइड

### मुख्य वेब, रिसर्च और कॉन्फ़िगरेशन (11)

| कमांड / विषय | गाइड | सारांश |
| --- | --- | --- |
| `bs search` / `bs search-batch` | [search.md](search.md) | डुप्लिकेट-रहित परिणामों के साथ समानांतर ज़ीरो-की मेटा-सर्च। |
| `bs fetch` | [fetch.md](fetch.md) | साफ़ Markdown, टेक्स्ट या HTML के लिए स्टेल्थ TLS पेज फ़ेचिंग (`--preset`)। |
| `bs extract` | [extract.md](../../../docs/extract.md) | CSS सेलेक्टर, मुख्य सामग्री और फ़ाइल एक्सपोर्ट के साथ HTTP रिक्वेस्ट। |
| `bs crawl` | [crawl.md](../../../docs/crawl.md) | `redb` चेकपॉइंट रिज़्यूम के साथ सीमित साइट क्रॉलिंग। |
| `bs map` | [map.md](../../../docs/map.md) | `/llms.txt`, `/robots.txt` और साइटमैप के माध्यम से साइट URL डिस्कवरी। |
| `bs batch` | [batch.md](../../../docs/batch.md) | `$prev.<id>` आउटपुट चेनिंग के साथ समानांतर DAG वर्कफ़्लो। |
| `bs research` | [research.md](research.md) | `[1]..[N]` साइटेशन के साथ 4-चरणीय ज़ीरो-LLM रिसर्च राउटर। |
| `bs docs` | [docs.md](../../../docs/docs.md) | लाइव लाइब्रेरी डॉक्स, `--llms`, `--diff` और `--stackoverflow`। |
| `bs config` | [config.md](../../../docs/config.md) | परसिस्टेंट `config.toml` टॉगल, कंट्रोल सेंटर और डॉट-कीज़। |
| `sources/` और OPML 2.0 | [sources.md](../../../docs/sources.md) | 14 फ़ेल-सेफ़ ओवरले डोमेन और OPML 2.0 फ़ीड इम्पोर्ट। |
| `bs-sdk` | [sdk.md](../../../docs/sdk.md) | टाइप्ड बिल्डर, हुक्स और SSRF-सेफ़ वेबहुक के साथ सुरक्षित Rust SDK। |

### डेवलपर, ऑडिट, सुरक्षा और डिज़ाइन (11)

| कमांड | गाइड | सारांश |
| --- | --- | --- |
| `bs skill-search` (`skill`) | [skill-search.md](../../../docs/skill-search.md) | स्टैटिक एजेंट स्किल डिस्कवरी, सुरक्षा जाँच और SHA-256 पिनिंग। |
| `bs git` | [git.md](../../../docs/git.md) | Git इंटेलिजेंस: मल्टी-फ़ोर्ज इंजेस्ट, `--arch` PageRank मैप और `--advise` ADR। |
| `bs pkg` | [pkg.md](../../../docs/pkg.md) | 12 रजिस्ट्रियाँ, OSV एडवाइज़री, `--latest`, `--check-manifest`, `--upgrade-plan`। |
| `bs audit` (`seo`) | [audit.md](../../../docs/audit.md) | 125+ SEO/GEO/AEO नियम, 4-सिग्नल ज़ीरो-की `--keywords`, `--a11y`, `--cro`, `redb` PageRank। |
| `bs hunter` (`osint`) | [hunter.md](hunter.md) | आइडेंटिटी लुकअप: हैंडल जाँच, RDAP, CT सबडोमेन, टेक स्टैक और IOC फ़ीड। |
| `bs design` | [design.md](../../../docs/design.md) | `DESIGN.md` एक्सट्रैक्शन, `--lint`, `--export dtcg\|css\|tailwind`, `--patterns`, `--breakpoints`। |
| `bs ui` | [ui.md](../../../docs/ui.md) | 150+ UI लाइब्रेरियाँ, 50 थीम प्रीसेट और 23 CRO फ़्रेमवर्क खोजें। |
| `bs fonts` | [fonts.md](../../../docs/fonts.md) | फ़ॉन्ट्स और कलर्स: 113 क्यूरेटेड + 1,700+ Fontsource फ़ॉन्ट्स, `--scale` और `--hygiene`। |
| `bs colors` | [colors.md](../../../docs/colors.md) | फ़ॉन्ट्स और कलर्स: WCAG/APCA, `--from-image` PNG एक्सट्रैक्ट (`32 MiB` गार्ड), `--combos`, `--shadcn`। |
| `bs apis` | [apis.md](../../../docs/apis.md) | लाइव `--check` HTTP/TLS प्रोब के साथ क्यूरेटेड पब्लिक API खोजें। |
| `bs free` | [free.md](../../../docs/free.md) | डेव/स्टूडेंट/स्टार्टअप क्रेडिट्स (`CC BY 4.0`), `--stack` और `--compare`। |

### डेटा, जॉब्स, सोशल और डिस्कवरी (26)

| कमांड | गाइड | सारांश |
| --- | --- | --- |
| `bs jobs` | [jobs.md](../../../docs/jobs.md) | ATS API, फ़्री रिमोट फ़ीड और क्षेत्रीय बोर्ड पर जॉब सर्च। |
| `bs papers` | [papers.md](../../../docs/papers.md) | एकेडमिक सर्च (arXiv, OpenAlex, Semantic Scholar, Europe PMC) + लीगल OA `--extract`/`--download`। |
| `bs patents` | [patents.md](../../../docs/patents.md) | कीवर्ड, असाइनी या इन्वेंटर द्वारा ज़ीरो-की पब्लिक Google Patents सर्च। |
| `bs academia` | [academia.md](../../../docs/academia.md) | यूनिवर्सिटी और स्कॉलरशिप (`.ics`, `--compare` Wikidata, `--live-dates`, 10 स्टूडेंट वीज़ा पोर्टल)। |
| `bs books` | [books.md](../../../docs/books.md) | लीगल ओपन-एक्सेस किताबें और पब्लिक-डोमेन लाइब्रेरियाँ + `--extract`/`--download`। |
| `bs dataset` | [dataset.md](../../../docs/dataset.md) | Hugging Face, Zenodo, OpenML, World Bank, OWID और Data.gov पर ज़ीरो-की डेटासेट सर्च। |
| `bs news` | [news.md](../../../docs/news.md) | 258 वेरिफ़ाइड RSS/Atom फ़ीड, OPML 2.0, Forex Factory और डेवलपर फ़ीड। |
| `bs reddit` | [reddit.md](../../../docs/reddit.md) | Reddit सर्च, थ्रेड्स, कमेंट ट्री और यूज़र हिस्ट्री। |
| `bs youtube` | [youtube.md](../../../docs/youtube.md) | YouTube सर्च, `--list-tracks` कैप्शन, ट्रांसक्रिप्ट और वैकल्पिक `compact_stt` हुक। |
| `bs x` | [x.md](../../../docs/x.md) | पब्लिक X / Twitter पोस्ट और प्रोफ़ाइल डिस्कवरी। |
| `bs linkedin` | [linkedin.md](../../../docs/linkedin.md) | पब्लिक LinkedIn प्रोफ़ाइल और पोस्ट डिस्कवरी। |
| `bs insta` | [insta.md](../../../docs/insta.md) | पब्लिक Instagram प्रोफ़ाइल और पोस्ट डिस्कवरी। |
| `bs facebook` | [facebook.md](../../../docs/facebook.md) | पब्लिक Facebook पेज और पोस्ट डिस्कवरी। |
| `bs tiktok` | [tiktok.md](../../../docs/tiktok.md) | पब्लिक TikTok वीडियो और क्रिएटर डिस्कवरी। |
| `bs doomscroll` | [doomscroll.md](../../../docs/doomscroll.md) | Reddit, News, YouTube, GitHub और X पर मल्टी-प्लेटफ़ॉर्म ट्रेंड रडार। |
| `bs intent` | [intent.md](../../../docs/intent.md) | समस्याओं, विकल्पों और how-to इरादे (intent) की खोज। |
| `bs communities` | [communities.md](../../../docs/communities.md) | ज़ीरो-की Discord, Threads, WhatsApp, Reddit, Facebook और X कम्युनिटी। |
| `bs music` | [music.md](../../../docs/music.md) | CC0/ओपन MusicBrainz, Cover Art, ListenBrainz, LRCLIB, Radio Browser और `--kind sfx`। |
| `bs sponsors` | [sponsors.md](../../../docs/sponsors.md) | इवेंट्स, वेंडर और स्पॉन्सर — OpenCollective GraphQL v2, GH Sponsors HTML, JSON-LD, ProPublica 990। |
| `bs shop` | [shop.md](shop.md) | शॉपिंग और कूपन — Open Facts, Open Prices, Wikidata GTIN, FX, ट्रैवल लिंक, WAF डायग्नोस्टिक्स। |
| `bs deals` | [deals.md](deals.md) | शॉपिंग और कूपन — CheapShark, OzBargain/DealNews RSS, ऑफ़िशियल ऑफ़र, कूपन-फ़ार्म ब्लॉकलिस्ट। |
| `bs investors` | [investors.md](../../../docs/investors.md) | स्टार्टअप, इन्वेस्टर और ग्रांट — SEC EDGAR `Form D`/`Form C`, `Form ADV` लिंक, ओपन डायरेक्टरी। |
| `bs visas` | [visas.md](../../../docs/visas.md) | ट्रैवल, वीज़ा और मैप्स — 15 ऑफ़िशियल सरकारी पोर्टल, 8 प्रकार, एंटी-स्पूफ़िंग गार्ड। |
| `bs startups` | [startups.md](../../../docs/startups.md) | स्टार्टअप, इन्वेस्टर और ग्रांट — `--mode launches\|funding\|funded\|launch\|sponsors\|investors`। |
| `bs media` | [media.md](../../../docs/media.md) | ज़ीरो-की Wikimedia, Openverse, NASA, Archive, Met, Art Institute, Iconify, Poly Haven (`gif`/`3d`)। |
| `bs maps` | [maps.md](../../../docs/maps.md) | ट्रैवल, वीज़ा और मैप्स — OpenStreetMap Nominatim/Overpass (`--preset`) या Google Maps। |

### लोकल फ़ाइलें, MCP और ऑपरेशन (8)

| कमांड / विषय | गाइड | सारांश |
| --- | --- | --- |
| `bs local` / `bs find` | [local.md](local.md) | रीड-ओनली लोकल फ़ाइल सर्च, प्रॉप्स/MIME स्पूफ़, आर्काइव, डुप्लिकेट, थ्रेट स्कैन और AI सेशन। |
| `bs mcp` | [mcp.md](mcp.md) | `stdio` या Streamable HTTP (`/mcp`) पर MCP सर्वर चलाएँ। |
| स्किल्स और प्लगइन्स | [skills.md](../../../docs/skills.md) | बंडल्ड स्किल परिभाषाएँ और प्लगइन इंटीग्रेशन मार्गदर्शन। |
| `bs install` (`install-mcp`) | [install-mcp.md](install-mcp.md) | समर्थित IDE और AI क्लाइंट्स में Beast Search रजिस्टर करें। |
| `bs uninstall` (`uninstall-mcp`) | [uninstall.md](../../../docs/uninstall.md) | लोकल IDE और क्लाइंट्स से Beast Search प्रविष्टियों को सटीक रूप से हटाएँ। |
| `bs bench` | [bench.md](../../../docs/bench.md) | बॉट-डिटेक्शन, सर्च क्वालिटी और CLI स्मोक बेंचमार्क चलाएँ। |
| `bs update` (`upgrade`) | [update.md](../../../docs/update.md) | `bs` के वेरिफ़ाइड GitHub Release अपडेट की जाँच या इंस्टॉलेशन करें। |
| `bs shell` | [shell.md](../../../docs/shell.md) | टर्मिनल में इंटरैक्टिव `bs>` REPL सेशन। |

## वैकल्पिक लोकल AI (`Vision, OCR & Embeddings`)

Beast Search को चलाने के लिए **किसी लोकल या क्लाउड AI मॉडल की आवश्यकता नहीं** होती है। विज़न एक्सट्रैक्शन, OCR और एम्बेडिंग के लिए वैकल्पिक, **डिफ़ॉल्ट रूप से बंद** साइडकार इंटीग्रेशन हुक्स `bs-core/src/local_ai.rs` में मौजूद हैं, ताकि जो टीमें लोकल मल्टीमॉडल एन् रिचमेंट चाहती हैं वे डिफ़ॉल्ट बाइनरी का आकार बढ़ाए बिना या अनिवार्य डिपेंडेंसी जोड़े बिना स्पष्ट रूप से ऑप्ट-इन कर सकें।

## लाइसेंस और ईमानदार ज़ीरो-की डिज़ाइन

Beast Search **`AGPL-3.0-only`** के अंतर्गत लाइसेंस प्राप्त है (`CC BY 4.0` डेटासेट एट्रिब्यूशन के लिए [`LICENSE`](../../..

मुख्य सर्च, फ़ेचिंग, एक्सट्रैक्शन, क्रॉलिंग, मैपिंग, डॉक्यूमेंटेशन लुकअप, रिसर्च, पैकेज मेटाडेटा और ओपन डेटासेट के लिए ज़ीरो API की की आवश्यकता होती है। सख्त लॉगिन वॉल वाले सोशल प्लेटफ़ॉर्म वैकल्पिक कुकी फ़ाइलों या बाहरी CDP एंडपॉइंट पास किए बिना आंशिक पब्लिक परिणाम लौटा सकते हैं। हर नेटवर्क कॉल SSRF जाँच लागू करता है ताकि प्राइवेट, लूपबैक और क्लाउड मेटाडेटा पते डिफ़ॉल्ट रूप से ब्लॉक रहें।
