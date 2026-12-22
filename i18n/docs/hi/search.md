# Beast Search `search` और `search-batch`: ज़ीरो-की वेब मेटा-सर्च

`bs search` पब्लिक सर्च इंजनों पर एक साथ मेटा-सर्च क्वेरी चलाता है और बिना किसी API की के डुप्लिकेट-रहित शीर्षक, URL और स्निपेट लौटाता है। `bs search-batch` एक ही कॉल में अधिकतम पाँच क्वेरीज़ को क्रम में चलाकर प्रत्येक क्वेरी के लिए डुप्लिकेट-रहित परिणाम लौटाता है।

## भाग 1 — मार्केटिंग अवलोकन

टर्मिनल या AI असिस्टेंट के भीतर से विश्वसनीय वेब लिंक खोजना आमतौर पर पेड सर्च API की के लिए रजिस्ट्रेशन करने, मासिक कोटा ट्रैक करने और क्रेडेंशियल रोटेट करने जैसा काम बन जाता है। जब कोई एक इंजन रिक्वेस्ट को थ्रॉटल कर देता है या कम परिणाम लौटाता है, तो स्क्रिप्ट टूट जाती हैं और एजेंट वर्कफ़्लो रुक जाते हैं।

`bs search` एक ओपन-सोर्स वेब सर्च MCP सर्वर और CLI है जो एक ही Rust बाइनरी (`26.647 MiB`, `54.16 ms` वार्म स्टार्टअप) में ज़ीरो API की एक्सेस पर आधारित है। आप एक बार प्रश्न पूछते हैं, और Beast Search कई पब्लिक इंजनों से एक साथ क्वेरी करता है, ओवरलैप होने वाले URL हटाता है और कॉम्पैक्ट टेक्स्ट या स्ट्रक्चर्ड JSON लौटाता है। लाइव `v0.2.0` बेंचमार्क (`bs bench --search`) में इसने `0.7565 s` मीडियन लेटेंसी और `20.57 MiB` RSS पर **`29 / 30` (`96.67%`)** आधिकारिक-डोमेन सटीकता हासिल की।

डेवलपर्स, शोधकर्ता और AI एजेंट `bs fetch` से पूरी सामग्री फ़ेच करने से पहले अपने उत्तरों को ताज़ा वेब पेजों पर आधारित करने के लिए `bs search` का उपयोग करते हैं। जब आपको एक साथ कई संबंधित पहलुओं को खोजना हो, तो `bs search-batch` राउंड ट्रिप बचाने के लिए एक ही कमांड में अधिकतम पाँच क्वेरीज़ चलाता है। यह `AGPL-3.0-only` के अंतर्गत रोज़मर्रा के तकनीकी लुकअप, डॉक्यूमेंटेशन डिस्कवरी और हल्के ऑटोमेशन के लिए सिंगल-प्रोवाइडर सर्च रैपर की जगह लेता है (`CLA.md` के माध्यम से कमर्शियल डुअल लाइसेंसिंग उपलब्ध है)।

## भाग 2 — तकनीकी संदर्भ

### आर्किटेक्चर आरेख

```mermaid
flowchart LR
    Q["क्वेरी / क्वेरीज़ (1..=5)"] --> CLI["bs search / search-batch"]
    Q --> MCP["MCP tool: search / search_batch"]
    CLI --> ENG["MetaSearchEngine (concurrent engines)"]
    MCP --> ENG
    ENG --> COOLDOWN["Per-engine cooldown & retry guard"]
    COOLDOWN --> DEDUP["Deduplicate & RRF/rank hits"]
    DEDUP --> FMT["Text (500-char snippets) or JSON"]
```

### CLI सिंटैक्स और फ़्लैग

`bs search`:

```bash
bs search <QUERY> [--limit <1..=20>] [--json]
```

| फ़्लैग | डिफ़ॉल्ट | विवरण |
| --- | --- | --- |
| `<QUERY>` | आवश्यक | सर्च क्वेरी स्ट्रिंग। |
| `--limit <N>` | `8` | अधिकतम परिणामों की संख्या (`1..=20`)। |
| `--json` | `false` | प्लेन-टेक्स्ट आउटपुट के बजाय स्ट्रक्चर्ड JSON उत्सर्जित करें। |

`bs search-batch`:

```bash
bs search-batch <QUERY_1> [QUERY_2 ... QUERY_5] [--limit <1..=20>] [--json]
```

| फ़्लैग | डिफ़ॉल्ट | विवरण |
| --- | --- | --- |
| `<QUERIES>` | आवश्यक | एक से पाँच सर्च क्वेरीज़ (`1..=5`)। |
| `--limit <N>` | `8` | प्रति क्वेरी अधिकतम परिणामों की संख्या (`1..=20`)। |
| `--json` | `false` | प्लेन-टेक्स्ट आउटपुट के बजाय स्ट्रक्चर्ड JSON उत्सर्जित करें। |

ग्लोबल कॉम्पैक्शन फ़्लैग (`--text-only`, `--max-chars`, `--budget-tokens`) भी प्लेन-टेक्स्ट आउटपुट पर लागू होते हैं।

### इनपुट फ़ॉर्म

- मानक कीवर्ड: `bs search "tokio select cancel safety"`
- मानक सर्च सिंटैक्स से डोमेन स्कोपिंग: `bs search "async trait site:docs.rs"`
- MCP `scope` पैरामीटर: जब `scope` किसी होस्टनेम जैसा दिखता है (उदाहरण के लिए `docs.rs`), तो Beast Search स्वतः क्वेरी में `site:docs.rs` जोड़ देता है।
- असमर्थित बैंग सिंटैक्स (`!!`) को अपस्ट्रीम भेजने से पहले ही स्पष्ट त्रुटि के साथ अस्वीकार कर दिया जाता है।

### MCP टूल्स और JSON उदाहरण

`search` हर MCP मोड (`lean`, `discover`, `full`, `custom`) में सक्षम होता है। `search_batch`, `full` मोड, `discover`, या `custom` मोड में सूचीबद्ध होने पर उपलब्ध होता है।

`search` कॉल करें:

```json
{
  "name": "search",
  "arguments": {
    "query": "rust clap derive subcommand",
    "limit": 5,
    "scope": "docs.rs"
  }
}
```

नमूना आउटपुट (MCP टूल द्वारा लौटाया गया प्लेन टेक्स्ट):

```text
1. clap - Rust
   https://docs.rs/clap/latest/clap/
   A simple to use, efficient, and full-featured Command Line Argument Parser.

2. Subcommand in clap - Rust
   https://docs.rs/clap/latest/clap/trait.Subcommand.html
   Parse a sub-command into a user-defined enum.
```

`search_batch` कॉल करें:

```json
{
  "name": "search_batch",
  "arguments": {
    "queries": ["rust serde_json value", "rust toml crate docs"],
    "limit": 5
  }
}
```

### `config.toml` टॉगल

```toml
[features.search]
enabled = true      # Enable bs search
batch = true        # Enable bs search-batch
safe_search = false # Prefer safe-search filtering when supported by engines
```

CLI से अपडेट करें:

```bash
bs config set features.search.safe_search true
```

### कैशिंग, रेट लिमिट और सेल्फ़-हीलिंग त्रुटियाँ

- सर्च क्वेरीज़ `1..=20` परिणामों (`DEFAULT_LIMIT = 8`, `MAX_LIMIT = 20`) तक सीमित हैं, और `search_batch` प्रति कॉल अधिकतम `5` क्वेरीज़ (`MAX_BATCH_QUERIES = 5`) स्वीकार करता है।
- AI कॉन्टेक्स्ट विंडो के लिए आउटपुट को पूर्वानुमेय रखने हेतु स्निपेट्स को `500` कैरेक्टर (`MAX_SNIPPET = 500`) तक छोटा और ट्रंकेट किया जाता है।
- यदि कोई अपस्ट्रीम इंजन विफल होता है, तो अन्य इंजन जारी रहते हैं; यदि हर इंजन कुछ भी नहीं लौटाता, तो Beast Search बताता है कि कौन-से इंजन विफल हुए और क्यों।

सेल्फ़-हीलिंग एरर एनवेलप उदाहरण (`--json`):

```json
{
  "error": "empty search query",
  "why": "search requires a non-empty query string.",
  "suggestion": "Pass a keyword or phrase after `bs search`.",
  "example": "bs search \"rust async runtime\" --limit 5"
}
```

### ईमानदार ज़ीरो-की सीमाएँ

क्योंकि `bs search` बिना API की के पब्लिक सर्च एंडपॉइंट्स पर क्वेरी करता है, इसलिए व्यक्तिगत इंजन कभी-कभी साझा IP को रेट-लिमिट कर सकते हैं या बहुत संकीर्ण क्वेरीज़ के लिए शून्य परिणाम दे सकते हैं। `bs search-batch` का संयम से उपयोग करें (अधिकतम 5 क्वेरीज़) और आधिकारिक पेजों को सीधे पढ़ने के लिए इसे `bs fetch` के साथ जोड़ें।

### अक्सर पूछे जाने वाले प्रश्न (FAQs)

**क्या `bs search` को Google, Bing या Brave API की की आवश्यकता है?**
नहीं। यह बिना किसी API की या साइनअप के पब्लिक इंजनों पर एक साथ क्वेरी करता है।

**मैं `bs search-batch` में कितनी क्वेरीज़ चला सकता हूँ?**
प्रति कमांड अधिकतम 5 क्वेरीज़, और प्रति क्वेरी 1 से 20 परिणाम।

**मैं परिणामों को किसी एक वेबसाइट तक कैसे सीमित करूँ?**
अपनी CLI क्वेरी में `site:example.com` का उपयोग करें, या MCP `search` टूल में `"scope": "example.com"` पास करें।

[Docs सूचकांक](README.md) पर वापस जाएँ।
