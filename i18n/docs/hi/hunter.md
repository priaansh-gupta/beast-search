# Identity Lookup (`bs hunter` / `bs osint`)

**Identity Lookup** (`bs hunter`, उपनाम `bs osint`) **480 हैंडल नियमों** पर यूज़रनेम उपलब्धता जांचता है, **IANA RDAP** डोमेन लुकअप करता है, सर्टिफिकेट ट्रांसपेरेंसी (`crt.sh`) से पैसिव सबडोमेन खोजता है, बिना ब्राउज़र के **60 टेक फ़िंगरप्रिंट्स** से वेबसाइट स्टैक पहचानता है, और ज़ीरो-की **TweetFeed Threat-Intel IOC** फ़ीड क्वेरी करता है।

वापस [डॉक्स इंडेक्स](README.md) · [स्किल सुरक्षा](../../../docs/skill-search.md) · [जॉब्स](../../../docs/jobs.md) · [APIs](../../../docs/apis.md)

## भाग 1 — मार्केटिंग ओवरव्यू

ब्रांड हैंडल की उपलब्धता जांचना, किसी संदिग्ध डोमेन के रजिस्ट्रेशन विवरण देखना, या हाल के थ्रेट फ़ीड्स में कोई इंडिकेटर खोजना आमतौर पर कई अलग-अलग वेबसाइटों और रेट लिमिट्स की मांग करता है।

Identity Lookup ये सभी पैसिव जांच एक ही Rust बाइनरी में समेटता है—बिना ब्राउज़र, बिना Python और बिना API की के। सुरक्षा विश्लेषक, फ़ाउंडर और डेवलपर्स कुछ ही सेकंड में हैंडल, डोमेन, टेक स्टैक और IOC देख सकते हैं।

## भाग 2 — तकनीकी संदर्भ

### आर्किटेक्चर (`v0.2.0`)

```mermaid
flowchart LR
    In["लक्ष्य: हैंडल, डोमेन, URL, IP या हैश"] --> R["Identity Lookup राउटर<br/>(bs hunter / bs osint / MCP: osint)"]
    R -->|"--handle"| H["480 हैंडल नियम"]
    R -->|"--rdap"| RD["IANA RDAP लुकअप"]
    R -->|"--subdomains"| CT["crt.sh सबडोमेन"]
    R -->|"--tech"| TF["60 टेक फ़िंगरप्रिंट्स"]
    R -->|"--ioc / --check-*"| IO["IOC मोड (TweetFeed)"]
    H --> Norm["SSRF-सुरक्षित मर्ज व --limit"]
    RD --> Norm
    CT --> Norm
    TF --> Norm
    IO --> Norm
    Norm --> Out["टेक्स्ट या --json"]
```

### उदाहरण

```bash
bs hunter octocat --handle --limit 50 --json
bs hunter example.com --rdap
bs hunter example.com --subdomains --json
bs hunter https://example.com --tech
bs hunter --ioc --ioc-window week --ioc-type domain --limit 20
bs hunter --check-ip 203.0.113.10 --json
```

### सुरक्षा और सीमाएं

- केवल पैसिव, पब्लिक, ज़ीरो-की एंडपॉइंट्स उपयोग किए जाते हैं; कोई सक्रिय पोर्ट स्कैनिंग या ब्रूट फ़ोर्सिंग नहीं।
- MCP टूल नाम: `osint` (उपनाम `hunter`), `full` (`41` टूल्स), `custom`, और `discover` (`2` टूल्स) में उपलब्ध।

[डॉक्स इंडेक्स](README.md) · [मुख्य पृष्ठ](../../../docs/README.md)
