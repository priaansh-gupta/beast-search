# लोकल फ़ाइल सर्च, रीड-ओनली फ़ाइल इंटेल और AI सेशन सर्च (`bs local`)

`bs local` (उपनाम `bs find` / `bs files`) फ़ज़ी पाथ, Tantivy BM25 कंटेंट, या हाइब्रिड रैंकिंग से लोकल प्रोजेक्ट फ़ाइलें खोजता है, 9 प्रदाताओं के लोकल AI कोडिंग सेशन लॉग सर्च करता है, और **100% रीड-ओनली फ़ाइल इंटेलिजेंस** (`--props`, `--all-drives`, `--list-archive`, `--duplicates`, `--scan`, `--check-scanners`) देता है। यह डिफ़ॉल्ट रूप से **fail-closed** `allow_local_roots` लागू करता है और `.git`, `.ssh`, `.env*` व क्रेडेंशियल फ़ाइलों को ब्लॉक करता है।

## भाग 1 — मार्केटिंग ओवरव्यू

अपने कंप्यूटर पर कोई नोट, कॉन्फ़िग कुंजी, नकली एक्सटेंशन वाली बाइनरी, या पिछली AI डीबगिंग चैट ढूँढने के लिए होम डायरेक्टरी को क्लाउड में इंडेक्स करने की ज़रूरत नहीं है।

`bs local` तेज़ पाथ सर्च, BM25 कंटेंट सर्च, बिना अनज़िप किए आर्काइव जांच, SHA-256 डुप्लीकेट डिटेक्शन और प्योर-रस्ट थ्रेट स्कैनिंग को एक ही ज़ीरो-की बाइनरी में लाता है। डिफ़ॉल्ट रूप से लोकल एक्सेस बंद रहता है और बिना आपकी अनुमति (`--root` या `config.toml`) के कोई फ़ाइल नहीं पढ़ी जाती।

## भाग 2 — तकनीकी संदर्भ

### आर्किटेक्चर आरेख

```mermaid
flowchart LR
    A["bs local / find / files (CLI / MCP)"] --> B{"सब-मोड"}
    B -- "--sessions" --> C["सेशन डिस्कवरी (9 प्रदाता)"]
    C --> D["संवेदनशील पाथ फ़िल्टर"]
    D --> E["फ़ज़ी / स्निपेट रैंकर (<=8 MiB/फ़ाइल)"]
    B -- "intel फ्लैग्स" --> INTEL["रीड-ओनली इंटेल (bs-local::intel)"]
    INTEL --> IP["--props (SHA-256 + MIME स्पूफ़)"]
    INTEL --> IA["--all-drives / --list-archive / --duplicates"]
    INTEL --> IS["--scan (YARA-जैसे नियम + git बैज) / --check-scanners"]
    B -- "search / --watch" --> F["SecurityPolicy (fail-closed allow_local_roots)"]
    F --> G{"ब्लॉक्ड पाथ?"}
    G -- हाँ --> H["LocalError::SensitivePathDenied"]
    G -- नहीं --> K["फ़ज़ी / Tantivy BM25 / हाइब्रिड"]
    E --> O["टेक्स्ट या JSON आउटपुट"]
    IP --> O
    IA --> O
    IS --> O
    K --> O
```

### उदाहरण

```bash
bs local "Cargo.toml" --root . --json
bs local "SlidingWindowCounter" --allow-local-root ./crates --mode bm25
bs local "mcp_mode" --sessions --json
bs local --props ./suspicious.pdf --json
bs local --list-archive ./bundle.tar.gz
bs local --duplicates --root ./docs --json
bs local --scan ./download.bin --json
bs local --check-scanners
```

### सुरक्षा और सीमाएं

- **Fail-closed:** बिना `--root` या `allow_local_roots` के सामान्य फ़ाइल सर्च अस्वीकार किया जाता है।
- **100% लोकल व ज़ीरो-की:** कोई नेटवर्क कॉल नहीं, कोई फ़ाइल अपलोड या ऑटो-एक्ज़ीक्यूट नहीं।

[डॉक्स इंडेक्स](README.md) · [मुख्य पृष्ठ](../../../docs/README.md)
