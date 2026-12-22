# Beast Search `research`: ज़ीरो-LLM मल्टी-एंगल डीप रिसर्च

`bs research` वेब सर्च और एकेडमिक पेपर API पर रिकर्सिव मल्टी-एंगल रिसर्च चलाता है, डोमेन-डायवर्सिटी Reciprocal Rank Fusion (RRF) के साथ स्रोतों को रैंक करता है, BM25 के साथ कॉन्टेक्स्ट को कॉम्प्रेस करता है और बिना किसी LLM API को कॉल किए `[1]..[N]` इनलाइन साइटेशन आउटपुट करता है।

## भाग 1 — मार्केटिंग अवलोकन

डीप-रिसर्च उत्पाद आमतौर पर आपको मासिक सब्सक्रिप्शन में बाँध देते हैं या सिर्फ़ स्रोतों को इकट्ठा करने और डुप्लिकेट हटाने में बड़े LLM टोकन बजट खर्च कर देते हैं। ज़्यादातर समय आपके पास पहले से ही एक सक्षम असिस्टेंट या अपना निर्णय होता है; आपको वास्तव में अलग-अलग डोमेन से लिए गए एक रैंक किए हुए, साइटेशन-रेडी एविडेंस पैक की ज़रूरत होती है।

`bs research` साइटेशन और ज़ीरो API की के साथ एक ओपन-सोर्स डीप रिसर्च CLI है। यह आपके प्रश्न को कई सर्च एंगल्स में फैलाता है, वैकल्पिक रूप से फ़्री एकेडमिक इंडेक्स (arXiv, Europe PMC और OpenAlex) से डेटा लाता है, परिणामों को Reciprocal Rank Fusion (RRF) से जोड़ता है, किसी एक डोमेन से आने वाले पेजों की सीमा तय करता है और आपके टोकन बजट में फ़िट होने के लिए BM25 से पैराग्राफ़ कॉम्प्रेस करता है। हर अंश के साथ `[1]..[N]` इनलाइन साइटेशन होता है।

इंजीनियर, विश्लेषक, छात्र और AI एजेंट `bs research` का उपयोग तब करते हैं जब वे एक सिंगल Rust बाइनरी में लोकल रूप से दोहराने योग्य और सत्यापित ब्रीफ़ चाहते हैं—ब्लैक-बॉक्स सब्सक्रिप्शन लॉक-इन के बिना स्रोत संग्रह को संश्लेषण (synthesis) से अलग करते हुए।

## भाग 2 — तकनीकी संदर्भ

### आर्किटेक्चर आरेख

```mermaid
flowchart LR
    Q["रिसर्च क्वेरी (depth 1..=3)"] --> ROUTER["Zero-LLM query expansion & intent/window filter"]
    ROUTER --> WEB["Meta-search (bs-search)"]
    ROUTER --> ACAD["Academic fan-out (arXiv, Europe PMC, OpenAlex)"]
    WEB --> RRF["Domain-diversity RRF (--per-domain)"]
    ACAD --> RRF
    RRF --> BM25["BM25 passage compression (--budget-tokens)"]
    BM25 --> OUT["Evidence pack with [1]..[N] citations"]
```

### CLI सिंटैक्स और फ़्लैग

```bash
bs research <QUERY> [--depth <1..=3>] [--per-domain <N>] \
  [--no-academic] [--json] [--budget-tokens <N>]
```

| फ़्लैग | डिफ़ॉल्ट | विवरण |
| --- | --- | --- |
| `<QUERY>` | आवश्यक | रिसर्च प्रश्न या विषय। |
| `--depth <N>` | `1` | रिकर्सिव विस्तार गहराई (`1..=3`)। |
| `--per-domain <N>` | `2` | प्रति डोमेन रखे जाने वाले अधिकतम साइटेड स्रोत। |
| `--no-academic` | `false` | एकेडमिक पेपर फ़ैन-आउट (arXiv, Europe PMC, OpenAlex) अक्षम करें। |
| `--budget-tokens <N>` | `8000` | रिसर्च कॉम्प्रेशन टोकन बजट नियंत्रित करने वाला ग्लोबल कॉम्पैक्शन फ़्लैग। |
| `--json` | `false` | फ़ॉर्मैटेड Markdown के बजाय स्ट्रक्चर्ड JSON उत्सर्जित करें। |

### MCP टूल और JSON उदाहरण

`research`, `full`, `discover` और `custom` MCP मोड में उपलब्ध है।

```json
{
  "name": "research",
  "arguments": {
    "query": "WebAssembly component model WASI 0.2 adoption",
    "depth": 2,
    "budget_tokens": 6000,
    "per_domain": 2,
    "academic": true,
    "window": "1y"
  }
}
```

अतिरिक्त MCP दिनांक और स्रोत फ़िल्टर: `window` (`24h`, `7d`, `30d`, `1y`), `from` (`YYYY-MM-DD`), `to` (`YYYY-MM-DD`), `ago` (`7d`, `2w`, `3m`), `span` (`2024..2025`), और `sources`।

नमूना आउटपुट (संक्षिप्त):

```markdown
## Evidence Pack: WebAssembly component model WASI 0.2 adoption

WASI 0.2 stabilized the component model interfaces for CLI and HTTP workloads [1].
Tooling across Rust and Go now targets preview2 components directly [2].

### Sources
[1] WASI 0.2 Release Notes — https://wasi.dev/
[2] Component Model Book — https://component-model.bytecodealliance.org/
```

### `config.toml` टॉगल

```toml
[features.research]
enabled = true  # Enable bs research
papers = true   # Enable bs papers
dataset = true  # Enable bs dataset
books = true    # Enable bs books
```

### कैशिंग, रेट लिमिट और सेल्फ़-हीलिंग त्रुटियाँ

- अनियंत्रित फ़ैन-आउट को रोकने के लिए रिकर्सन गहराई को `1..=3` तक सख्ती से सीमित किया गया है।
- `--per-domain` (डिफ़ॉल्ट `2`) किसी एक SEO फ़ार्म या विकी को बिब्लियोग्राफ़ी पर कब्ज़ा करने से रोकता है।
- `--budget-tokens` (डिफ़ॉल्ट `8000`) LLM कॉन्टेक्स्ट विंडो में प्रवेश करने से पहले कॉम्प्रेस्ड आउटपुट के आकार को सीमित करता है।

सेल्फ़-हीलिंग एरर एनवेलप उदाहरण (`--json`):

```json
{
  "error": "empty query",
  "why": "research requires a non-empty question or topic.",
  "suggestion": "Provide a research topic after `bs research`.",
  "example": "bs research \"QUIC congestion control\" --depth 2 --per-domain 2"
}
```

### ईमानदार ज़ीरो-की सीमाएँ

`bs research` ज़ीरो LLM और ज़ीरो पेड सर्च API का उपयोग करता है। यह किसी जनरेटिव मॉडल द्वारा लिखा गया निबंध नहीं बल्कि रैंक किए गए, साइटेड अंश तैयार करता है। अंतिम निष्कर्ष निकालने के लिए इसके आउटपुट को अपने लोकल असिस्टेंट या AI मॉडल के साथ जोड़ें, और महत्वपूर्ण तथ्यों की सीधे लिंक किए गए `[1]..[N]` प्राथमिक URL से पुष्टि करें।

### अक्सर पूछे जाने वाले प्रश्न (FAQs)

**क्या `bs research` को OpenAI या Anthropic की की आवश्यकता है?**
नहीं। यह ज़ीरो-LLM क्वेरी एक्सपेंशन, RRF रैंकिंग और BM25 कॉम्प्रेशन लोकल रूप से करता है।

**यह डिफ़ॉल्ट रूप से किन एकेडमिक स्रोतों से क्वेरी करता है?**
arXiv, Europe PMC और OpenAlex। एकेडमिक फ़ैन-आउट अक्षम करने के लिए `--no-academic` (या MCP में `"academic": false`) पास करें।

**मैं एक ही वेबसाइट से आने वाले परिणामों की संख्या कैसे सीमित करूँ?**
`--per-domain 2` (या अधिकतम डोमेन विविधता के लिए `1`) का उपयोग करें।

[Docs सूचकांक](README.md) पर वापस जाएँ।
