# Beast Search MCP सर्वर (`bs mcp`)

`bs mcp`, `stdio` (डिफ़ॉल्ट) या Streamable HTTP (`/mcp`) पर Beast Search को Model Context Protocol (MCP) सर्वर के रूप में उपलब्ध कराता है। यह **39 टूल्स** में चार एक्सपोज़र मोड (`lean`, `discover`, `full` और `custom`) का समर्थन करता है, ताकि कोडिंग असिस्टेंट कम कॉन्टेक्स्ट बजट के भीतर रहें और हर वेब, डेवलपर, रिसर्च व लोकल क्षमता पहुँच में बनी रहे।

## भाग 1 — मार्केटिंग अवलोकन

MCP टूल ब्लोट किसी AI असिस्टेंट की कॉन्टेक्स्ट विंडो को ख़त्म करने के सबसे तेज़ तरीकों में से एक है: हर टर्न में दर्जनों बड़े JSON स्कीमा डालने से यूज़र के प्रश्न पूछने से पहले ही हज़ारों टोकन खर्च हो जाते हैं। टीमें कोड के लिए जगह बचाने के चक्कर में उपयोगी टूल्स को अक्षम कर देती हैं।

`bs mcp` एक ही `26.647 MiB` Rust बाइनरी (`54.16 ms` वार्म स्टार्टअप, `0` `unsafe` ब्लॉक, `0` CVE) में चार साफ़ एक्सपोज़र टियर्स के साथ कॉन्टेक्स्ट-विंडो ब्लोट को हल करता है:

- **`discover` (2 राउटर टूल्स — `search_tools` + `call_tool`):** `1,022` RPC chars (`941` tools JSON, `~235` टोकन) — `full` की तुलना में **`-96.3%`**। सभी 39 टूल्स पर डायनामिक टूल डिस्कवरी मेटा-राउटर।
- **`lean` (2 कोर टूल्स — `search` + `fetch`):** `1,033` RPC chars (`989` tools JSON, `~247` टोकन)।
- **`full --compact-schemas` (39 टूल्स):** `12,952` RPC chars (`12,871` tools JSON, `~3,218` टोकन) — `full` की तुलना में **`-49.7%`**।
- **`full` (39 टूल्स):** `25,680` RPC chars (`25,599` tools JSON, `~6,400` टोकन बेसलाइन)।

डेवलपर्स, टीमों और सेल्फ़-होस्टेड एजेंट रनर्स के लिए यह मल्टी-कंटेनर क्लाउड API ब्रिज की जगह एक सिंगल लोकल MCP सर्वर देता है, जिसमें सेल्फ़-हीलिंग `ErrorEnvelope` रिस्पॉन्स और बड़े आउटपुट के लिए स्वचालित स्पिल-फ़ाइल ट्रंकेशन शामिल है।

## भाग 2 — तकनीकी संदर्भ

### आर्किटेक्चर आरेख

```mermaid
flowchart LR
    A["MCP Host (IDE / Agent)"] --> B{"Transport"}
    B -- "stdio (default)" --> C["serve_stdio"]
    B -- "--http (/mcp)" --> D["serve_http (axum)"]
    D --> E["Auth / Host / Origin + Rate Limiter (120/60s)"]
    C --> F["McpServer (4 exposure modes)"]
    E --> F
    F -- "lean (1,033 chars)" --> G["search + fetch"]
    F -- "discover (1,022 chars, -96.3%)" --> H["search_tools + call_tool"]
    F -- "full (39 tools, 25,680 / 12,952 compact)" --> I["All 39 tools"]
    F -- "custom" --> J["--tools / config.toml"]
    G --> K["Work Semaphore (4) + PageCache (16 / 4 MiB / 5m TTL)"]
    H --> K
    I --> K
    J --> K
    K --> L["Tool crates + spill-file guard (<=8 MiB/file)"]
    L --> M["ErrorEnvelope self-healing on error"]
```

### सटीक CLI सिंटैक्स और फ़्लैग

```text
bs mcp [OPTIONS]
```

| फ़्लैग | डिफ़ॉल्ट | विवरण |
| --- | --- | --- |
| `--http` | `false` | `stdio` के बजाय Streamable HTTP (`POST /mcp`) पर सर्व करें। |
| `--host <HOST>` | `127.0.0.1` | `--http` के लिए बाइंड होस्ट। |
| `--port <PORT>` | `8080` | `--http` के लिए बाइंड पोर्ट। |
| `--auth-token <TOKEN>` | env `BEAST_MCP_AUTH_TOKEN` | `--http` के लिए साझा Bearer टोकन। |
| `--allowed-host <HOST>` | कोई नहीं | DNS-रीबाइंडिंग सुरक्षा के लिए अनुमत `Host` हेडर मान (दोहराने योग्य)। |
| `--no-auth` | `false` | नॉन-लूपबैक इंटरफ़ेस पर बिना प्रमाणीकरण `--http` की अनुमति दें। |
| `--mode <MODE>` | `lean` | टूल प्रोफ़ाइल: `lean`, `discover`, `full`, या `custom`। |
| `--compact-schemas` | `false` | `tools/list` और लेज़ी डिस्कवरी स्कीमा से विस्तृत विवरण और एनोटेशन हटाएँ। |
| `--tools <LIST>` | कोई नहीं | कॉमा से अलग किए गए सक्षम MCP टूल्स (`--mode custom` के साथ प्रयुक्त)। |
| `--extended-params` | `false` | `lean` मोड में `fetch` पर `format` और `css_selector` प्रदर्शित करें। |
| `--wrap-untrusted` | `false` | बाहरी अविश्वसनीय टूल रिस्पॉन्स को स्पष्ट प्रॉम्प्ट-इंजेक्शन बाउंड्री टैग में लपेटें। |
| `--no-fallbacks` | `false` | ब्लॉक होने पर लिंक-प्रीव्यू फ़ॉलबैक यूज़र एजेंट अक्षम करें। |
| `--cdp-url <WS_URL>` | कोई नहीं | वैकल्पिक बाहरी Chromium WebSocket CDP एंडपॉइंट (`ws://...`)। |

ग्लोबल कॉम्पैक्शन फ़्लैग `bs mcp` पर भी लागू होते हैं: `--text-only`, `--max-chars <N>` और `--budget-tokens <N>`।

सामान्य उदाहरण:

```bash
# Default stdio server in lean mode (search + fetch)
bs mcp

# 2-tool progressive-discovery router with compact schemas
bs mcp --mode discover --compact-schemas

# Custom subset over stdio
bs mcp --mode custom --tools search,fetch,docs,pkg,research

# Streamable HTTP with Bearer auth and Host allowlist
BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080
```

### MCP मोड और कॉपी-पेस्ट JSON

`discover` मोड में `tools/list` केवल `call_tool` और `search_tools` प्रदर्शित करता है।

उदाहरण `search_tools` रिक्वेस्ट:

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

उदाहरण `call_tool` रिक्वेस्ट:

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

मानक मैनुअल `mcpServers` कॉन्फ़िग स्निपेट:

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

### `config.toml` टॉगल

जब `--mode custom` बिना `--tools` के चलाया जाता है, तो `bs mcp`, `config.toml` से `enabled_tools` लोड करता है। यह `local` टूल के लिए `allow_local_roots` भी पढ़ता है।

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
allow_local_roots = []
```

### कैशिंग, रेट लिमिट और सुरक्षा नियम

- **PageCache (`bs-mcp`):** `(url, format, outline, prune, no_links, max_chars)` से की-युक्त इन-मेमोरी LRU कैश। `16` पेज (`KEPT_PAGES`), कुल अधिकतम `4 MiB` (`MAX_CACHE_BYTES`) और `5 मिनट` TTL (`PAGE_TTL = 300s`) रखता है।
- **Fetch चंकिंग:** प्रति `fetch` चंक अधिकतम `40,000` कैरेक्टर (`PAGE_CHARACTERS`) लौटाता है। पेजिनेट करने के लिए `offset` पास करें।
- **वर्क कॉन्करेंसी:** `4` समानांतर टूल इनवोकेशन (`WORK_CONCURRENCY`) तक सीमित।
- **HTTP ट्रांसपोर्ट लिमिट (`--http`):** `POST /mcp` रिक्वेस्ट बॉडी को `1 MiB` (`MAX_BODY`) पर सीमित करता है, प्रति क्लाइंट IP `60` सेकंड में `120` रिक्वेस्ट का स्लाइडिंग-विंडो रेट लिमिटर लागू करता है, DNS रीबाइंडिंग के खिलाफ `Origin` और `Host` हेडर सत्यापित करता है और जब तक `--no-auth` स्पष्ट रूप से पास न किया जाए, नॉन-लूपबैक इंटरफ़ेस पर Bearer ऑथ लागू करता है।
- **प्रॉम्प्ट-इंजेक्शन बाउंड्री:** मॉडल को लौटाए गए बाहरी कंटेंट को सीमांकित करने के लिए `--wrap-untrusted` पास करें।
- **सेल्फ़-हीलिंग त्रुटि उदाहरण:** अमान्य CDP URL पास करने पर सर्वर शुरू होने से पहले ही स्पष्ट सत्यापन त्रुटि मिलती है, और `discover` मोड में किसी अज्ञात टूल को कॉल करने पर `search_tools` जाँचने का सुझाव दिया जाता है।

### ईमानदार ज़ीरो-की सीमाएँ

- मुख्य `search`, `fetch`, `docs`, `research`, `pkg`, `dataset`, `jobs`, `books`, `ui`, `fonts`, `colors`, `apis` और `free` के लिए किसी API की या बाहरी हेडलेस ब्राउज़र की आवश्यकता नहीं है।
- गेटेड सोशल स्रोत (जैसे X, LinkedIn, Instagram, TikTok, या रेट-लिमिटेड Reddit एंडपॉइंट) चुपचाप खाली आउटपुट के साथ सफल होने के बजाय स्पष्ट चेतावनियाँ लौटाते हैं।
- `--cdp-url` वैकल्पिक है और केवल तभी पहले से चल रहे ब्राउज़र से जुड़ता है जब आप इसे प्रदान करना चुनते हैं।

### अक्सर पूछे जाने वाले प्रश्न (FAQ)

**मुझे किस MCP मोड से शुरुआत करनी चाहिए?**
यदि आपको न्यूनतम कॉन्टेक्स्ट लागत के साथ केवल वेब सर्च और फ़ेचिंग चाहिए तो `lean` का उपयोग करें, या यदि आप केवल दो राउटर टूल्स (`search_tools` और `call_tool`) के माध्यम से सभी डोमेन तक पहुँचना चाहते हैं तो `discover` का उपयोग करें।

**क्या `--http` के लिए प्रमाणीकरण आवश्यक है?**
लूपबैक बाइंडिंग (`127.0.0.1`) लोकल क्लाइंट्स के लिए काम करती है। नॉन-लूपबैक बाइंडिंग के लिए `--auth-token` (या `BEAST_MCP_AUTH_TOKEN`) सेट करें; `--no-auth` पास किए बिना अनऑथेंटिकेटेड रिमोट बाइंडिंग अस्वीकार कर दी जाती है।

**मैं टूल परिभाषाओं से टोकन उपयोग कैसे कम करूँ?**
`--mode discover` को `--compact-schemas` के साथ जोड़ें, जो `name`, `inputSchema.type`, `required`, `enum` और नेस्टेड प्रॉपर्टी टाइप्स को रखते हुए विस्तृत विवरण और एनोटेशन हटा देता है।

## `v0.2.0` सत्यापित स्कीमा टियर्स और सेल्फ़-हीलिंग

| MCP मोड | टूल्स | RPC Chars | Tools JSON | अनुमानित टोकन | `full` की तुलना में बचत |
| --- | --- | --- | --- | --- | --- |
| **`discover`** | `2` (`search_tools`, `call_tool`) | **`1,022`** | `941` | `~235` | **`-96.3%`** |
| **`lean`** | `2` (`search`, `fetch`) | **`1,033`** | `989` | `~247` | — (`1,100`-char सीमा के भीतर) |
| **`full --compact-schemas`** | **`39`** | **`12,952`** | `12,871` | `~3,218` | **`-49.7%`** |
| **`full`** | **`39`** | **`25,680`** | `25,599` | `~6,400` | बेसलाइन |

- **स्पिल-फ़ाइल ट्रंकेशन गार्ड:** बड़े टूल आउटपुट को उसी स्थान पर कॉम्पैक्ट किया जाता है और `[Truncated — Full output saved: <path>]` संकेत के साथ एक लोकल स्पिल फ़ाइल (`MAX_SPILL_FILE_BYTES = 8 MiB`, `MAX_SPILL_FILES = 32`, `MAX_SPILL_TOTAL_BYTES = 32 MiB`) में सहेजा जाता है।
- **सेल्फ़-हीलिंग `ErrorEnvelope`:** टूल त्रुटियाँ `did_you_mean`, `retry_example` और `hint` फ़ील्ड के साथ स्ट्रक्चर्ड डायग्नोस्टिक्स (`blocked_captcha`, `rate_limited`, `upstream_timeout`, `not_found`, `network_error`, `invalid_query`) उत्सर्जित करती हैं ताकि एजेंट एक ही टर्न में स्वयं को सुधार सकें।
- **नॉन-ब्लॉकिंग ऑनबोर्डिंग हिंट:** जब `first_run_seen == false` हो और `remind_after_sessions` सेट न हो, तो `mcp`, `stdio` को ब्लॉक किए बिना या चैट में की/OTP माँगे बिना एक कॉम्पैक्ट 4-विकल्प हिंट (डिफ़ॉल्ट ज़ीरो-की Lean, कस्टमाइज़ मोड/फ़ीचर, वैकल्पिक सोशल-ओनली BYOK नोट, बाद में याद दिलाएँ) दिखाता है।

[Docs सूचकांक](README.md)
