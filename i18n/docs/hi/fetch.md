# Beast Search `fetch`: Markdown के लिए स्टेल्थ वेब पेज फ़ेचर

`bs fetch` ब्राउज़र जैसे TLS इम्परसोनेशन के साथ वेब पेज डाउनलोड करता है, ज़रूरत पड़ने पर ऑफ़लाइन QuickJS बॉट-चैलेंज सॉल्विंग चलाता है और HTML को साफ़ Markdown, प्लेन टेक्स्ट या रॉ HTML में बदलता है। यह बिना किसी हेडलेस Chromium इंस्टॉल के एक ही बाइनरी में लोकल रूप से चलता है।

## भाग 1 — मार्केटिंग अवलोकन

साधारण HTTP क्लाइंट से आधुनिक वेब पेज पढ़ना अक्सर विफल हो जाता है। साइट्स बॉट-चेक इंटरस्टीशियल लौटाती हैं, लेखों को नेविगेशन की भीड़ में लपेट देती हैं, या डॉक्यूमेंटेशन के कुछ पैराग्राफ़ पढ़ने के लिए भी भारी हेडलेस ब्राउज़र प्रोसेस चलाने के लिए मजबूर करती हैं।

`bs fetch` Rust में नेटिव TLS इम्परसोनेशन के साथ एक हेडलेस ब्राउज़र विकल्प है। एक सिंगल `26.647 MiB` बाइनरी (`54.16 ms` वार्म स्टार्टअप) में पैक, यह सर्वर द्वारा समर्थित होने पर Markdown रिस्पॉन्स नेगोशिएट करता है, मेन्यू और बॉयलरप्लेट हटाता है और समर्थित JavaScript जाँच को सैंडबॉक्स्ड QuickJS रनटाइम में ऑफ़लाइन चलाता है। लाइव `v0.2.0` बेंचमार्क (`bs bench --bots`) में इसने `1.4579 s` मीडियन लेटेंसी और `41.42 MiB` RSS पर **`44 / 61` (`72.13%`)** बॉट-सुरक्षित साइट्स पास कीं।

लेखक, इंजीनियर और AI एजेंट Chromium इंस्टॉल किए बिना या प्रति-पेज क्लाउड शुल्क दिए बिना डॉक्स, ब्लॉग और पब्लिक फ़ोरम से साफ़ Markdown खींचने के लिए इसका उपयोग करते हैं। स्कैन किए गए या इमेज-हैवी पेजों के लिए वैकल्पिक लोकल AI OCR और विज़न साइडकार हुक्स (`compact_extract`, `ocr_mobile`, `vision_model`) जोड़े जा सकते हैं—जो डिफ़ॉल्ट रूप से बंद हैं, बिना किसी बंडल्ड वेट के और स्वचालित प्योर-Rust फ़ॉलबैक के साथ।

## भाग 2 — तकनीकी संदर्भ

### आर्किटेक्चर आरेख

```mermaid
flowchart LR
    URL["लक्ष्य URL (http / https)"] --> SSRF["SSRF guard (bs-core)"]
    SSRF --> TLS["Stealth TLS fetch (safari/chrome/firefox/edge)"]
    TLS --> CHK{"Bot challenge?"}
    CHK -- "Yes" --> QJS["Offline QuickJS solver (bs-challenge)"]
    CHK -- "No" --> EXT["bs-extract (HTML to md/text/html)"]
    QJS --> EXT
    EXT --> AI{"Optional local_ai sidecar?"}
    AI -- "Off (default) / absent" --> CACHE["PageCache (16 pages, 4 MiB, 5m TTL)"]
    AI -- "Configured" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> CACHE
    CACHE --> OUT["Chunked output (40,000 chars/chunk)"]
```

### CLI सिंटैक्स और फ़्लैग

```bash
bs fetch <URL> [--format <md|text|html>] [-s|--css <SELECTOR>] \
  [--impersonate <safari|chrome|firefox|edge|random|none>] \
  [--no-fallbacks] [--no-challenges] [--timeout <MS>] \
  [--raw] [--outline] [--no-links] [--json]
```

| फ़्लैग | डिफ़ॉल्ट | विवरण |
| --- | --- | --- |
| `<URL>` | आवश्यक | लक्ष्य `http://` या `https://` URL। |
| `--format <FMT>` | `md` | आउटपुट फ़ॉर्मैट (`md`, `markdown`, `text`, या `html`)। |
| `-s`, `--css <SEL>` | कोई नहीं | मेल खाने वाले एलिमेंट निकालने के लिए वैकल्पिक CSS सेलेक्टर। |
| `--impersonate <PROF>` | `safari` | ब्राउज़र TLS इम्परसोनेशन (`safari`, `chrome`, `firefox`, `edge`, `random`, `none`)। |
| `--no-fallbacks` | `false` | ब्लॉक होने पर लिंक-प्रीव्यू फ़ॉलबैक यूज़र एजेंट अक्षम करें। |
| `--no-challenges` | `false` | ऑफ़लाइन QuickJS बॉट-चैलेंज सॉल्विंग अक्षम करें। |
| `--timeout <MS>` | `30000` | मिलीसेकंड में कुल फ़ेच टाइमआउट। |
| `--raw` | `false` | Markdown नेगोशिएशन और कंटेंट प्रूनिंग अक्षम करें। |
| `--outline` | `false` | कैरेक्टर ऑफ़सेट के साथ H1-H3 हेडिंग आउटलाइन पहले जोड़ें। |
| `--no-links` | `false` | एंकर टेक्स्ट रखते हुए हाइपरलिंक टारगेट हटाएँ। |
| `--json` | `false` | फ़ॉर्मैटेड टेक्स्ट के बजाय स्ट्रक्चर्ड JSON उत्सर्जित करें। |

### इनपुट फ़ॉर्म

- पूरे HTTP/HTTPS URL: `bs fetch https://example.com/docs`
- CSS के साथ लक्षित एक्सट्रैक्शन: `bs fetch https://example.com -s "article main"`
- MCP में लंबे पेज नेविगेशन: दोबारा फ़ेच किए बिना कैश से अगला `40,000`-कैरेक्टर स्लाइस पढ़ने के लिए पिछले चंक के अंत से `offset` पास करें।

### MCP टूल और JSON उदाहरण

`fetch`, `lean`, `discover`, `full` और `custom` MCP मोड में उपलब्ध है। `lean` मोड में जब तक `--extended-params` सेट न हो (जो `format` और `css_selector` जोड़ता है), केवल `url` और `offset` प्रदर्शित होते हैं। `full` और `custom` मोड में `raw`, `outline`, `no_links` और `max_chars` भी उपलब्ध होते हैं।

```json
{
  "name": "fetch",
  "arguments": {
    "url": "https://example.com/guide",
    "offset": 0,
    "format": "markdown",
    "outline": true
  }
}
```

नमूना आउटपुट:

```markdown
# Example Guide
Source: https://example.com/guide

## Outline
- H1 Example Guide (offset 0)
- H2 Installation (offset 142)

## Installation
Install the single binary and run `bs --help`.
```

### `config.toml` टॉगल

```toml
[features.fetch]
enabled = true            # Enable bs fetch
extract = true            # Enable bs extract
map = true                # Enable bs map
crawl = true              # Enable bs crawl
offline_challenges = true # Enable offline QuickJS challenge solving
```

### कैशिंग, रेट लिमिट और सेल्फ़-हीलिंग त्रुटियाँ

- MCP `fetch` निकाले गए पेजों को इन-मेमोरी बाइट-बाउंडेड LRU कैश (`KEPT_PAGES = 16`, `MAX_CACHE_BYTES = 4 MiB`, `PAGE_TTL = 5 minutes`) में संग्रहीत करता है।
- कैश कीज़ में `url`, `format`, `outline`, `prune`, `no_links` और `max_chars` शामिल हैं। `css_selector` वाली रिक्वेस्ट कैश को बायपास करती हैं।
- रिस्पॉन्स अधिकतम `40,000` कैरेक्टर (`PAGE_CHARACTERS = 40_000`) के चंक्स में निरंतरता के लिए `offset` पॉइंटर के साथ लौटाए जाते हैं।
- समानांतर MCP टूल निष्पादन 4 एक साथ इनवोकेशन (`WORK_CONCURRENCY = 4`) तक सीमित है।

सेल्फ़-हीलिंग एरर एनवेलप उदाहरण (`--json`):

```json
{
  "error": "unsupported --impersonate 'opera'",
  "why": "The requested TLS impersonation profile is not recognized.",
  "suggestion": "Choose one of: safari, chrome, firefox, edge, random, none.",
  "example": "bs fetch https://example.com --impersonate chrome"
}
```

### वैकल्पिक लोकल AI साइडकार हुक्स (`Vision, OCR & Embeddings`)

`bs-core` में वैकल्पिक **Vision, OCR & Embeddings** वर्कफ़्लो के लिए प्योर-Rust, ज़ीरो-C-FFI साइडकार हुक्स (`local_ai`) शामिल हैं:

- **`compact_extract`** — एक्सट्रैक्शन, डेंस एम्बेडिंग और राउटिंग के लिए टियर्ड लेयर स्लाइसिंग (`low`: 2–4 लेयर, `medium`: 10–16 लेयर, `high`: 20 लेयर)।
- **`ocr_mobile`** — मोबाइल ONNX OCR पैक (या `low` पर तेज़/छोटा OCR)।
- **`vision_model`** — विज़न OCR और सीन कैप्शनिंग (`high` पर सक्षम)।

लोकल AI डिफ़ॉल्ट रूप से `tier = "off"` पर है, जिसमें **ज़ीरो बंडल्ड मॉडल वेट्स**, **ज़ीरो स्वचालित डाउनलोड** और **ज़ीरो C FFI** हैं। यदि यह अक्षम है या कोई कॉन्फ़िगर किया गया साइडकार बाइनरी गायब है, तो Beast Search `LocalAiOutcome::Fallback` लौटाता है और प्योर-Rust `bs-extract` / `BM25F` पाइपलाइन पर सुचारू रूप से जारी रहता है। सेटअप कीज़ के लिए [कॉन्फ़िगरेशन](../../../docs/config.md) देखें।

### ईमानदार ज़ीरो-की सीमाएँ

`bs fetch` वास्तविक ब्राउज़र इंजन में पूरे सिंगल-पेज वेब एप्लिकेशन निष्पादित नहीं करता है, और यह इंटरैक्टिव CAPTCHA या पेवॉल्ड लॉगिन को बायपास नहीं करेगा। जब किसी साइट को पूर्ण DOM रनटाइम या लॉगिन सेशन की आवश्यकता हो, तो MCP में वैकल्पिक बाहरी CDP एंडपॉइंट (`bs mcp --cdp-url ws://...`) पास करें या जहाँ समर्थित हो वहाँ कुकीज़ स्पष्ट रूप से एक्सपोर्ट करें।

### अक्सर पूछे जाने वाले प्रश्न (FAQs)

**क्या `bs fetch` Chromium या Playwright इंस्टॉल करता है?**
नहीं। यह नेटिव Rust TLS इम्परसोनेशन और एक एम्बेडेड ऑफ़लाइन QuickJS चैलेंज सॉल्वर का उपयोग करता है।

**मैं MCP में कॉन्टेक्स्ट को भरे बिना बहुत लंबे वेब पेज को कैसे पढ़ूँ?**
`offset: 0` के साथ `fetch` कॉल करें। प्रत्येक रिस्पॉन्स 40,000 कैरेक्टर पर सीमित है और आपको 5-मिनट के LRU कैश से अगला हिस्सा खींचने के लिए अगला `offset` देता है।

**`--raw` क्या बदलता है?**
यह Markdown कंटेंट नेगोशिएशन और ह्यूरिस्टिक कंटेंट प्रूनिंग को छोड़ देता है, और अनप्रून्ड एक्सट्रैक्शन आउटपुट लौटाता है।

[Docs सूचकांक](README.md) पर वापस जाएँ।
