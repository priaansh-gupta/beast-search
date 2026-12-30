# Bons plans et coupons (`bs deals`)

**Bons plans et coupons** (`bs deals`) trouve des offres issues de sources vérifiées et des pages officielles de marchands sur CheapShark, le flux RSS OzBargain, le flux RSS DealNews, les URLs propriétaires `/deals`/`/offers`/`/student-discount`/`/sales` et des communautés Reddit sélectionnées — avec une **liste noire stricte de fermes à coupons SEO** et une **provenance `VerifiedStatus` explicite** sur chaque élément.

Retour à l'[Index de la documentation](../../../docs/README.md) · [Achats et recherche de produits](shop.md) · [Offres gratuites et crédits](../../../docs/free.md) · [Communautés](../../../docs/communities.md) · [Reddit](../../../docs/reddit.md)

## Partie 1 — Présentation produit

Chercher un code promo en ligne vous mène généralement sur des fermes de spam remplies de codes expirés ou inventés. Cela fait perdre du temps et nuit à la confiance — surtout lorsqu'un assistant IA vous promet une réduction au paiement à partir d'extraits obsolètes.

Beast Search filtre les fermes à coupons avant même que les résultats ne vous parviennent. Il rassemble des flux publics transparents, pointe directement vers les pages officielles de promotions et de réductions étudiantes des marchands et étiquette chaque offre avec une provenance claire — sans jamais garantir une remise avant que vous ne la vérifiiez au paiement.

À qui il s'adresse :

- **Joueurs PC et acheteurs tech** qui suivent les réductions en direct signalées par la communauté avec des liens sources transparents.
- **Étudiants et acheteurs économes** qui trouvent les promotions officielles et réductions étudiantes sans spam de coupons.
- **Assistants IA** qui restituent des flux d'offres clairement étiquetés sans promettre de codes non vérifiés.

---

## Partie 2 — Référence technique

### Architecture (`v0.2.0`)

```mermaid
flowchart LR
    In["Requête, catégorie, région"] --> R["Deals Router<br/>(bs deals / MCP: deals)"]
    R --> CS["API CheapShark<br/>(conserve redirect?dealID=...)"]
    R --> RSS["RSS OzBargain & DealNews<br/>(bons plans communautaires)"]
    R --> OFF["URLs d'offres officielles<br/>(/deals /offers /student-discount /sales)"]
    R --> SUB["Subreddits de bons plans Reddit<br/>(deals_subreddits)"]
    CS --> BL["Liste noire fermes à coupons<br/>(is_blocked_coupon_farm)"]
    RSS --> BL
    OFF --> BL
    BL --> PROV["Provenance VerifiedStatus +<br/>DEAL_DISCLAIMER"]
    SUB --> PROV
    PROV --> Out["Texte brut ou --json"]
```

### Syntaxe CLI et options

```text
bs deals [query] [OPTIONS]
```

| Flag | Défaut | Objectif |
| :--- | :--- | :--- |
| `[query]` | optionnel | Mot-clé, titre de jeu, boutique ou filtre de marque. |
| `--category <cat>` | `general` | Catégorie : `general`, `tech`, `games`, `groceries`, `travel`, `student` ou `tickets`. |
| `--region <code>` | aucun | Indication de région optionnelle (ex. `us`, `au`, `uk`, `eu`, `in`). |
| `--limit <n>` | `15` | Nombre maximal d'offres à renvoyer. |
| `--json` | `false` | Émet une sortie JSON structurée (`DealsReport`). |

### Garanties de provenance, d'attribution et de filtrage

- **Énumération `VerifiedStatus` :**
  - `MerchantOfficial` — URLs propriétaires officielles d'offres, promotions ou réductions étudiantes.
  - `CommunityReported` — Flux communautaires tels que OzBargain RSS, DealNews RSS et CheapShark.
  - `ExpiredReported` — Offres marquées comme expirées dans les métadonnées amont.
  - `Unverified` — Toute autre source dont la validité au paiement ne peut être confirmée.
- **Liste noire des fermes à coupons (`BLOCKED_COUPON_FARM_DOMAINS` / `is_blocked_coupon_farm`) :** Écarte les fermes SEO peu fiables tout en autorisant explicitement les agrégateurs communautaires transparents (`ozbargain.com.au`, `dealnews.com`).
- **Attribution CheapShark :** Conserve toujours l'URL de redirection obligatoire `https://www.cheapshark.com/redirect?dealID=...` (`CHEAPSHARK_REDIRECT_BASE`).
- **Avertissement obligatoire (`DEAL_DISCLAIMER`) :** Chaque `DealsReport` inclut une mention explicite indiquant que `bs deals` **ne garantit jamais la validité au paiement**.

### Exemples

```bash
# Search PC game deals via CheapShark
bs deals "elden ring" --category games --limit 10 --json

# Browse tech deals with region context
bs deals "nvme ssd" --category tech --region au --limit 10

# Find official student discount and offer pages for a brand
bs deals "github" --category student --json
```

### Outil MCP

Nom de l'outil : `deals`, disponible dans les modes `full` (41 outils), `custom` et `discover` (2 outils).

**Requête :**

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

**Exemple de réponse (abrégé) :**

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

### Interrupteurs `config.toml` (Personnalisation)

```toml
[features.deals]
enabled = true
```

```bash
bs config set features.deals.enabled false
```

### Limites de débit, sécurité et `ErrorEnvelope` autoréparatrice

- **Flux publics respectueux :** Utilise les flux RSS publics standard et les endpoints JSON CheapShark sans clé API requise.
- **Protection SSRF :** Toutes les requêtes sortantes appliquent la validation SSRF et la revalidation des redirections.
- **`ErrorEnvelope` autoréparatrice :** Les catégories non prises en charge renvoient une enveloppe exploitable avec `hint` et `retry_example` :

```json
{
  "error": "config",
  "message": "Unsupported deals category 'cars'",
  "hint": "Use one of: general, tech, games, groceries, travel, student, tickets.",
  "retry_example": "bs deals \"laptop\" --category tech --limit 10 --json"
}
```

- **Notes BYOK et authentification :** Zéro clé API, compte ou cookie requis.

### Limites honnêtes sans clé

- **Ne garantit jamais la validité au paiement :** Chaque rapport contient `DEAL_DISCLAIMER` et la provenance `VerifiedStatus` explicite.
- **Pas de fermes à coupons SEO :** Les domaines figurant dans `BLOCKED_COUPON_FARM_DOMAINS` sont exclus.
- **Préserve les redirections CheapShark :** Les liens obligatoires `cheapshark.com/redirect?dealID=...` ne sont jamais supprimés ni réécrits.

### FAQ

**`bs deals` garantit-il qu'un code promo fonctionne au paiement ?**
Non. Les offres expirent vite et dépendent de la région, de l'éligibilité du panier et du statut du compte. `bs deals` indique la provenance (`VerifiedStatus`) et ne garantit jamais la validité au paiement.

**Pourquoi OzBargain et DealNews sont-ils autorisés alors que les fermes à coupons sont bloquées ?**
`ozbargain.com.au` et `dealnews.com` sont des flux communautaires transparents avec des indicateurs d'expiration, alors que les fermes SEO publient régulièrement des codes fabriqués ou expirés.

**Comment `bs deals` gère-t-il les liens CheapShark ?**
Il conserve textuellement l'URL de redirection requise `https://www.cheapshark.com/redirect?dealID=...`.
