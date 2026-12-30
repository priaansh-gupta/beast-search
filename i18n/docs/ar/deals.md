# العروض والكوبونات (`bs deals`)

يعثر **العروض والكوبونات** (`bs deals`) على عروض من مصادر موثقة وصفحات عروض المتاجر الرسمية عبر CheapShark وOzBargain RSS وDealNews RSS وروابط الطرف الأول `/deals` و`/offers` و`/student-discount` و`/sales` ومجتمعات عروض Reddit المختارة — مع **قائمة حظر صارمة لمزارع كوبونات SEO** ومصدر **`VerifiedStatus` صريح** على كل عنصر.

العودة إلى [فهرس التوثيق](../../../docs/README.md) · [التسوق والبحث عن المنتجات](shop.md) · [الباقات المجانية والأرصدة](../../../docs/free.md) · [المجتمعات](../../../docs/communities.md) · [Reddit](../../../docs/reddit.md)

## الجزء 1 — نظرة عامة

عادةً ما يقودك البحث عن رمز كوبون عبر الإنترنت إلى مزرعة من الصفحات المزعجة التي تروّج لأكواد خصم منتهية الصلاحية أو مختلقة. وهذا يهدر الوقت ويقوّض الثقة — خصوصًا عندما يعدك مساعد ذكاء اصطناعي بتوفير عند الدفع بناءً على مقتطفات قديمة.

يقوم Beast Search بتصفية مزارع الكوبونات قبل أن تصل النتائج إليك. فهو يجمع خلاصات العروض العامة الشفافة، ويربط مباشرة بصفحات عروض المتاجر الرسمية وخصومات الطلاب، ويضع وسمًا واضحًا لمصدر كل عرض حتى تعرف دائمًا من أين جاء — ولا يدّعي أبدًا أن الخصم مضمون قبل أن تتحقق منه عند الدفع.

لمن هذه الأداة:

- **لاعبو الحاسوب ومشترو التقنية** الذين يتابعون خصومات المجتمع الحية مع روابط مصادر شفافة.
- **الطلاب والمتسوقون بميزانية محدودة** الذين يبحثون عن تخفيضات المتاجر الرسمية وخصومات الطلاب دون إزعاج الكوبونات.
- **مساعدو الذكاء الاصطناعي** الذين يعيدون خلاصات عروض موسومة بوضوح دون وعود مبالغ فيها بأكواد غير متحققة.

---

## الجزء 2 — المرجع التقني

### البنية (`v0.2.0`)

```mermaid
flowchart LR
    In["استعلام، فئة، منطقة"] --> R["موجّه العروض<br/>(bs deals / MCP: deals)"]
    R --> CS["CheapShark API<br/>(يحتفظ بـ redirect?dealID=...)"]
    R --> RSS["OzBargain وDealNews RSS<br/>(عروض أبلغ عنها المجتمع)"]
    R --> OFF["روابط عروض الطرف الأول<br/>(/deals /offers /student-discount /sales)"]
    R --> SUB["مجموعات Reddit للعروض<br/>(deals_subreddits)"]
    CS --> BL["قائمة حظر مزارع الكوبونات<br/>(is_blocked_coupon_farm)"]
    RSS --> BL
    OFF --> BL
    BL --> PROV["مصدر VerifiedStatus +<br/>DEAL_DISCLAIMER"]
    SUB --> PROV
    PROV --> Out["نص عادي أو --json"]
```

### صيغة CLI والخيارات

```text
bs deals [query] [OPTIONS]
```

| الخيار | الافتراضي | الغرض |
| :--- | :--- | :--- |
| `[query]` | اختياري | كلمة مفتاحية، عنوان لعبة، اسم متجر، أو فلتر علامة تجارية. |
| `--category <cat>` | `general` | الفئة: `general`، `tech`، `games`، `groceries`، `travel`، `student`، أو `tickets`. |
| `--region <code>` | لا يوجد | تلميح منطقة اختياري (مثل `us`، `au`، `uk`، `eu`، `in`). |
| `--limit <n>` | `15` | الحد الأقصى لعدد عناصر العروض. |
| `--json` | `false` | إخراج JSON منظم (`DealsReport`). |

### ضمانات المصدر والإسناد وقائمة الحظر

- **التعداد `VerifiedStatus`:**
  - `MerchantOfficial` — روابط عروض/تخفيضات/خصومات طلاب رسمية من الطرف الأول.
  - `CommunityReported` — خلاصات عروض مجتمعية مثل OzBargain RSS وDealNews RSS وCheapShark.
  - `ExpiredReported` — عروض موسومة بأنها منتهية الصلاحية في بيانات المصدر.
  - `Unverified` — أي مصدر آخر لا يمكن تأكيد حالته عند الدفع.
- **قائمة حظر مزارع الكوبونات (`BLOCKED_COUPON_FARM_DOMAINS` / `is_blocked_coupon_farm`):** تزيل مزارع كوبونات SEO منخفضة الثقة مع السماح صراحةً بمجمّعات العروض المجتمعية الشفافة (`ozbargain.com.au`، `dealnews.com`).
- **إسناد CheapShark:** يحتفظ دائمًا برابط إعادة التوجيه المطلوب `https://www.cheapshark.com/redirect?dealID=...` (`CHEAPSHARK_REDIRECT_BASE`).
- **إخلاء مسؤولية إلزامي (`DEAL_DISCLAIMER`):** يتضمن كل `DealsReport` إخلاء مسؤولية صريحًا بأن `bs deals` **لا يدّعي أبدًا صلاحية الكود عند الدفع**.

### أمثلة

```bash
# البحث عن عروض ألعاب الحاسوب عبر CheapShark
bs deals "elden ring" --category games --limit 10 --json

# تصفح عروض التقنية مع سياق المنطقة
bs deals "nvme ssd" --category tech --region au --limit 10

# العثور على صفحات خصومات الطلاب والعروض الرسمية لعلامة تجارية
bs deals "github" --category student --json
```

### أداة MCP

اسم الأداة: `deals`، متوفرة في أوضاع `full` (41 أداة) و`custom` و`discover` (أداتان).

**الطلب:**

```json
{
  "name": "deals",
  "arguments": {
    "query": "nvme ssd",
    "category": "tech",
    "region": "us",
    "limit": 5
  }
}
```

**استجابة نموذجية (مختصرة):**

```json
{
  "category": "tech",
  "disclaimer": "Deals and promo links are informational only; checkout validity is never guaranteed.",
  "items": [
    {
      "title": "Example NVMe SSD Deal",
      "source": "dealnews",
      "verified_status": "CommunityReported"
    }
  ],
  "subreddits": ["r/buildapcsales", "r/deals"]
}
```

### إعدادات `config.toml` (التخصيص)

```toml
[features.deals]
enabled = true
```

```bash
bs config set features.deals.enabled false
```

### حدود المعدل، الأمان، و`ErrorEnvelope` ذاتي الإصلاح

- **خلاصات عامة لطيفة:** يستخدم خلاصات RSS العامة ونقاط نهاية CheapShark JSON بدون أي مفاتيح API مطلوبة.
- **حماية SSRF:** تفرض جميع الطلبات الصادرة التحقق من SSRF وإعادة التحقق بعد إعادة التوجيه.
- **`ErrorEnvelope` ذاتي الإصلاح:** الفئات غير المدعومة تُصدر مغلفًا قابلًا للتنفيذ مع `hint` و`retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported deals category 'cars'",
  "hint": "Use one of: general, tech, games, groceries, travel, student, tickets.",
  "retry_example": "bs deals \"laptop\" --category tech --limit 10 --json"
}
```

- **ملاحظات BYOK والمصادقة:** لا تتطلب أي مفاتيح API أو حسابات أو ملفات تعريف ارتباط.

### الحدود الصادقة بدون مفاتيح

- **لا يدّعي أبدًا الصلاحية عند الدفع:** يحمل كل تقرير `DEAL_DISCLAIMER` ومصدر `VerifiedStatus` صريحًا.
- **لا حشو من مزارع كوبونات SEO:** تُستبعد النطاقات المدرجة في `BLOCKED_COUPON_FARM_DOMAINS`.
- **يحافظ على إعادة توجيه CheapShark:** روابط `cheapshark.com/redirect?dealID=...` المطلوبة لا تُحذف ولا يُعاد كتابتها أبدًا.

### الأسئلة الشائعة

**هل يضمن `bs deals` أن رمز الكوبون يعمل عند الدفع؟**
لا. تنتهي صلاحية العروض بسرعة وتعتمد على المنطقة وأهلية السلة وحالة الحساب. يبلغ `bs deals` عن المصدر (`VerifiedStatus`) ولا يدّعي أبدًا صلاحية الكود عند الدفع.

**لماذا يُسمح بـ OzBargain وDealNews بينما تُحظر مزارع الكوبونات؟**
`ozbargain.com.au` و`dealnews.com` هما خلاصتا عروض مجتمعية شفافة تتضمن مؤشرات انتهاء الصلاحية، بينما تنشر مزارع كوبونات SEO عادةً أكوادًا مختلقة أو منتهية.

**كيف يتعامل `bs deals` مع روابط CheapShark؟**
يحتفظ برابط إعادة التوجيه المطلوب من CheapShark `https://www.cheapshark.com/redirect?dealID=...` كما هو حرفيًا.
