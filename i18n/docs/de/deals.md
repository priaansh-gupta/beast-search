# Angebote & Gutscheine (`bs deals`)

**Angebote & Gutscheine** (`bs deals`) findet verifizierte Quellenangebote und offizielle Händler-Aktionsseiten über CheapShark, OzBargain RSS, DealNews RSS, First-Party-URLs (`/deals`/`/offers`/`/student-discount`/`/sales`) und kuratierte Reddit-Deal-Communities — mit einer strikten **Blocklist gegen SEO-Gutscheinfarmen** und expliziter **`VerifiedStatus`-Herkunft** für jeden Eintrag.

Zurück zum [Dokumentationsindex](../../../docs/README.md) · [Einkaufen & Produktsuche](shop.md) · [Gratis-Tarife & Credits](../../../docs/free.md) · [Communities](../../../docs/communities.md) · [Reddit](../../../docs/reddit.md)

## Teil 1 — Produktüberblick

Wer online nach einem Gutscheincode sucht, landet meistens auf Spam-Farmen voller abgelaufener oder erfundener Codes. Das kostet Zeit und verspielt Vertrauen — besonders wenn ein KI-Assistent auf Basis veralteter Snippets Rabatte an der Kasse verspricht.

Beast Search filtert Gutscheinfarmen heraus, bevor Ergebnisse überhaupt bei Ihnen ankommen. Es bündelt transparente öffentliche Deal-Feeds, verlinkt direkt auf offizielle Aktions- und Studierendenrabattseiten der Händler und kennzeichnet jeden Eintrag klar mit seiner Herkunft — ohne jemals eine Gültigkeit an der Kasse zu garantieren.

Für wen es gedacht ist:

- **PC-Gamer & Technik-Käufer**, die von der Community gemeldete Live-Rabatte mit transparenten Quellenlinks verfolgen.
- **Studierende & Sparfüchse**, die offizielle Händleraktionen und Studierendenrabatte ohne Gutschein-Spam finden.
- **KI-Assistenten**, die klar gekennzeichnete Deal-Feeds zurückgeben, ohne ungeprüfte Codes zu versprechen.

---

## Teil 2 — Technische Referenz

### Architektur (`v0.2.0`)

```mermaid
flowchart LR
    In["Anfrage, Kategorie, Region"] --> R["Deals Router<br/>(bs deals / MCP: deals)"]
    R --> CS["CheapShark API<br/>(behält redirect?dealID=...)"]
    R --> RSS["OzBargain & DealNews RSS<br/>(Community-Deals)"]
    R --> OFF["Offizielle Angebots-URLs<br/>(/deals /offers /student-discount /sales)"]
    R --> SUB["Reddit-Deal-Subreddits<br/>(deals_subreddits)"]
    CS --> BL["Gutscheinfarm-Blocklist<br/>(is_blocked_coupon_farm)"]
    RSS --> BL
    OFF --> BL
    BL --> PROV["VerifiedStatus-Herkunft +<br/>DEAL_DISCLAIMER"]
    SUB --> PROV
    PROV --> Out["Klartext oder --json"]
```

### CLI-Syntax & Flags

```text
bs deals [query] [OPTIONS]
```

| Flag | Standard | Zweck |
| :--- | :--- | :--- |
| `[query]` | optional | Stichwort, Spieltitel, Shopname oder Markenfilter. |
| `--category <cat>` | `general` | Kategorie: `general`, `tech`, `games`, `groceries`, `travel`, `student` oder `tickets`. |
| `--region <code>` | keiner | Optionaler Regionshinweis (z. B. `us`, `au`, `uk`, `eu`, `in`). |
| `--limit <n>` | `15` | Maximale Anzahl zurückgegebener Angebote. |
| `--json` | `false` | Strukturierte JSON-Ausgabe (`DealsReport`). |

### Herkunfts-, Attributions- und Blocklist-Garantien

- **`VerifiedStatus`-Enum:**
  - `MerchantOfficial` — Offizielle First-Party-Angebots-, Sale- oder Studierendenrabatt-URLs.
  - `CommunityReported` — Community-Deal-Feeds wie OzBargain RSS, DealNews RSS und CheapShark.
  - `ExpiredReported` — In Upstream-Metadaten als abgelaufen markierte Angebote.
  - `Unverified` — Jede andere Quelle, deren Gültigkeit an der Kasse nicht bestätigt werden kann.
- **Gutscheinfarm-Blocklist (`BLOCKED_COUPON_FARM_DOMAINS` / `is_blocked_coupon_farm`):** Entfernt wenig vertrauenswürdige SEO-Gutscheinfarmen und lässt transparente Community-Aggregatoren (`ozbargain.com.au`, `dealnews.com`) explizit zu.
- **CheapShark-Attribution:** Behält stets die erforderliche Weiterleitungs-URL `https://www.cheapshark.com/redirect?dealID=...` (`CHEAPSHARK_REDIRECT_BASE`) bei.
- **Pflichthinweis (`DEAL_DISCLAIMER`):** Jeder `DealsReport` enthält einen ausdrücklichen Hinweis, dass `bs deals` **niemals die Gültigkeit an der Kasse garantiert**.

### Beispiele

```bash
# Search PC game deals via CheapShark
bs deals "elden ring" --category games --limit 10 --json

# Browse tech deals with region context
bs deals "nvme ssd" --category tech --region au --limit 10

# Find official student discount and offer pages for a brand
bs deals "github" --category student --json
```

### MCP-Tool

Tool-Name: `deals`, verfügbar in den Modi `full` (41 Tools), `custom` und `discover` (2 Tools).

**Anfrage:**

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

**Beispielantwort (gekürzt):**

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

### `config.toml`-Schalter (Anpassbarkeit)

```toml
[features.deals]
enabled = true
```

```bash
bs config set features.deals.enabled false
```

### Rate-Limits, Sicherheit & selbstheilende `ErrorEnvelope`

- **Höfliche öffentliche Feeds:** Nutzt standardmäßige öffentliche RSS-Feeds und CheapShark-JSON-Endpoints ohne API-Keys.
- **SSRF-Schutz:** Alle ausgehenden Anfragen erzwingen SSRF-Prüfung und Redirect-Neuvalidierung.
- **Selbstheilende `ErrorEnvelope`:** Nicht unterstützte Kategorien liefern eine verwertbare Fehlerhülle mit `hint` und `retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported deals category 'cars'",
  "hint": "Use one of: general, tech, games, groceries, travel, student, tickets.",
  "retry_example": "bs deals \"laptop\" --category tech --limit 10 --json"
}
```

- **BYOK- & Auth-Hinweise:** Keine API-Keys, Konten oder Cookies erforderlich.

### Ehrliche Grenzen ohne API-Keys

- **Garantiert niemals Gültigkeit an der Kasse:** Jeder Bericht enthält `DEAL_DISCLAIMER` und explizite `VerifiedStatus`-Herkunft.
- **Kein SEO-Gutscheinfarm-Spam:** Domains auf `BLOCKED_COUPON_FARM_DOMAINS` werden ausgeschlossen.
- **Behält CheapShark-Redirects bei:** Erforderliche Links auf `cheapshark.com/redirect?dealID=...` werden weder entfernt noch umgeschrieben.

### Häufige Fragen (FAQ)

**Garantiert `bs deals`, dass ein Gutscheincode an der Kasse funktioniert?**
Nein. Angebote laufen schnell ab und hängen von Region, Warenkorb und Kontostatus ab. `bs deals` nennt die Herkunft (`VerifiedStatus`) und garantiert niemals Gültigkeit an der Kasse.

**Warum sind OzBargain und DealNews erlaubt, während Gutscheinfarmen blockiert werden?**
`ozbargain.com.au` und `dealnews.com` sind transparente Community-Feeds mit Ablaufhinweisen, während SEO-Gutscheinfarmen regelmäßig erfundene oder abgelaufene Codes veröffentlichen.

**Wie geht `bs deals` mit CheapShark-Links um?**
Es erhält die erforderliche Weiterleitungs-URL `https://www.cheapshark.com/redirect?dealID=...` unverändert.
