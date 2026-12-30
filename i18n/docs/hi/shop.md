# शॉपिंग और प्रोडक्ट लुकअप (`bs shop`)

**शॉपिंग और प्रोडक्ट लुकअप** (`bs shop`) ज़ीरो-की प्रोडक्ट सर्च, GTIN/EAN/UPC बारकोड रिज़ॉल्यूशन, क्राउड-सोर्स्ड प्राइस रिकॉर्ड, लाइव FX कन्वर्ज़न, फ़्लाइट/ट्रेन तुलना लिंक, और गेटेड मार्केटप्लेस के लिए ईमानदार WAF/CAPTCHA डायग्नोस्टिक्स देता है—`bs-extract::commerce` के प्योर-रस्ट फ़िक्स्ड-पॉइंट `Money` पार्सर और मर्चेंट एक्सट्रैक्टर्स के साथ।

वापस [डॉक्स इंडेक्स](README.md) · [डील्स व कूपन](deals.md) · [स्मार्ट एक्सट्रैक्ट](../../../docs/extract.md) · [मैप्स](../../../docs/maps.md) · [वीज़ा](../../../docs/visas.md)

## भाग 1 — मार्केटिंग ओवरव्यू

अलग-अलग देशों में कीमतें तुलना करना, ओपन कैटलॉग से बारकोड जांचना, या शिपिंग व मुद्रा रूपांतरण के बाद असली बचत निकालना अक्सर विज्ञापन-भरे एग्रीगेटर और बॉट-वॉल्स में उलझा देता है।

`bs shop` केवल **खुले, सत्यापनीय डेटा** और **ईमानदार रिपोर्टिंग** पर काम करता है। यह Amazon या Walmart से नकली स्क्रैप कीमतें दिखाने के बजाय Open Food/Products/Beauty/Pet Food Facts, Open Prices, और Wikidata `wdt:P3962` से डेटा लाता है, 24 घंटे कैश किए गए Frankfurter FX से मुद्रा बदलता है, और फ़्लाइट/ट्रेन के लिए साफ़ तुलना लिंक बनाता है। गेटेड साइट मिलने पर यह ईमानदारी से `blocked_waf` या `captcha_required` बताता है।

## भाग 2 — तकनीकी संदर्भ

### आर्किटेक्चर (`v0.2.0`)

```mermaid
flowchart LR
    In["क्वेरी, बारकोड या रूट"] --> R["Shop राउटर<br/>(bs shop / MCP: shop)"]
    R -->|"--kind product"| OF["Open Food / Products /<br/>Beauty / Pet Food Facts"]
    R -->|"--kind barcode"| BC["Open Facts + Open Prices +<br/>Wikidata wdt:P3962 + वैकल्पिक UPCITEMDB_KEY"]
    R -->|"--kind flights / trains"| TR["निर्धारक तुलना लिंक<br/>(source_type: comparison_link)"]
    R -->|"गेटेड URL जांच"| WAF["detect_gated_marketplace<br/>(blocked_waf / captcha_required)"]
    OF --> FX["Frankfurter FX<br/>(24h FileCache)"]
    BC --> FX
    FX --> COMM["bs-extract::commerce<br/>(फ़िक्स्ड-पॉइंट Money, JSON-LD, Shopify, Woo)"]
    TR --> Out["टेक्स्ट या --json"]
    WAF --> Out
    COMM --> Out
```

### CLI सिंटैक्स और उदाहरण

```bash
bs shop "oat milk" --kind product --currency USD --limit 5 --json
bs shop 3017620422003 --kind barcode --currency EUR --json
bs shop "NYC to LON" --kind flights --json
bs shop "LON to PAR" --kind trains --json
```

### सीमाएं और सुरक्षा

- **कोई WAF/CAPTCHA बायपास नहीं:** `amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com`, `shopping.google.com` के लिए केवल ईमानदार डायग्नोस्टिक्स देता है।
- **ज़ीरो आवश्यक API की:** `UPCITEMDB_KEY` केवल वैकल्पिक है।
- **MCP टूल:** `shop` (`full` में `41` टूल्स, `custom`, और `discover` में `2` टूल्स)।

[डॉक्स इंडेक्स](README.md) · [मुख्य पृष्ठ](../../../docs/README.md)
