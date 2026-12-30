# डील्स और कूपन (`bs deals`)

**डील्स और कूपन** (`bs deals`) CheapShark, OzBargain RSS, DealNews RSS, आधिकारिक `/deals`/`/offers`/`/student-discount`/`/sales` पेजों और चुने हुए Reddit डील्स कम्युनिटी से ऑफ़र खोजता है—सख्त **SEO कूपन-फ़ार्म ब्लॉकलिस्ट** और स्पष्ट **`VerifiedStatus` प्रोवेनेंस** के साथ।

वापस [डॉक्स इंडेक्स](README.md) · [शॉपिंग व प्रोडक्ट लुकअप](shop.md) · [फ़्री टियर्स व क्रेडिट्स](../../../docs/free.md) · [कम्युनिटी](../../../docs/communities.md) · [Reddit](../../../docs/reddit.md)

## भाग 1 — मार्केटिंग ओवरव्यू

ऑनलाइन कूपन कोड ढूँढते समय अक्सर नकली या एक्सपायर हो चुके कोड वाली SEO स्पैम साइटें मिलती हैं। इससे समय बर्बाद होता है और AI एजेंट भी गलत डिस्काउंट का भरोसा दिला सकते हैं।

`bs deals` पारदर्शी पब्लिक डील्स फ़ीड्स (CheapShark, OzBargain RSS, DealNews RSS) और ब्रांड के आधिकारिक ऑफ़र पेज दिखाता है, SEO कूपन फ़ार्म को पहले ही फ़िल्टर कर देता है, और हर आइटम पर स्पष्ट `VerifiedStatus` तथा `DEAL_DISCLAIMER` देता है—कभी भी चेकआउट पर कोड चलने की गारंटी नहीं देता।

## भाग 2 — तकनीकी संदर्भ

### आर्किटेक्चर (`v0.2.0`)

```mermaid
flowchart LR
    In["क्वेरी, श्रेणी, क्षेत्र"] --> R["Deals राउटर<br/>(bs deals / MCP: deals)"]
    R --> CS["CheapShark API<br/>(redirect?dealID=... सुरक्षित)"]
    R --> RSS["OzBargain & DealNews RSS"]
    R --> OFF["आधिकारिक ऑफ़र URL<br/>(/deals /offers /student-discount /sales)"]
    R --> SUB["Reddit डील्स सबरेडिट्स"]
    CS --> BL["कूपन-फ़ार्म ब्लॉकलिस्ट<br/>(is_blocked_coupon_farm)"]
    RSS --> BL
    OFF --> BL
    BL --> PROV["VerifiedStatus +<br/>DEAL_DISCLAIMER"]
    SUB --> PROV
    PROV --> Out["टेक्स्ट या --json"]
```

### CLI सिंटैक्स और उदाहरण

```bash
bs deals "elden ring" --category games --limit 10 --json
bs deals "nvme ssd" --category tech --region au --limit 10
bs deals "github" --category student --json
```

### सीमाएं और सुरक्षा

- **`VerifiedStatus`:** `MerchantOfficial`, `CommunityReported`, `ExpiredReported`, या `Unverified`।
- **ब्लॉकलिस्ट:** `BLOCKED_COUPON_FARM_DOMAINS` नकली कूपन साइटों को रोकती है while `ozbargain.com.au` और `dealnews.com` अनुमत रहते हैं।
- **MCP टूल:** `deals` (`full` में `41` टूल्स, `custom`, और `discover` में `2` टूल्स)।

[डॉक्स इंडेक्स](README.md) · [मुख्य पृष्ठ](../../../docs/README.md)
