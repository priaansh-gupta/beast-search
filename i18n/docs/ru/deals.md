# Скидки и купоны (`bs deals`)

**Скидки и купоны** (`bs deals`) находит акции из проверяемых источников и официальные страницы предложений продавцов через CheapShark, OzBargain RSS, DealNews RSS, первичные URL `/deals`/`/offers`/`/student-discount`/`/sales` и подобранные сообщества Reddit — со строгим **чёрным списком SEO-ферм купонов** и явным статусом **`VerifiedStatus`** у каждого элемента.

Назад к [индексу документации](../../../docs/README.md) · [Покупки и поиск товаров](shop.md) · [Бесплатные тарифы и кредиты](../../../docs/free.md) · [Сообщества](../../../docs/communities.md) · [Reddit](../../../docs/reddit.md)

## Часть 1 — Обзор возможностей

Поиск промокода в интернете обычно приводит на ферму спам-страниц с мёртвыми или выдуманными кодами. Это тратит время и подрывает доверие — особенно когда ИИ-ассистент обещает скидку на кассе на основе устаревшего сниппета.

Beast Search отсеивает купонные фермы ещё до того, как результаты попадут к вам. Он собирает прозрачные публичные ленты скидок, ведёт напрямую на официальные страницы акций и студенческих скидок и маркирует происхождение каждого предложения, чтобы вы всегда знали источник — и никогда не гарантирует работу кода до проверки при оформлении заказа.

Кому это нужно:

- **Геймерам и покупателям техники**, отслеживающим живые скидки сообщества с прозрачными ссылками.
- **Студентам и экономным покупателям**, ищущим официальные распродажи и студенческие программы без купонного спама.
- **ИИ-ассистентам**, возвращающим честно промаркированные подборки акций без ложных обещаний.

---

## Часть 2 — Техническая документация

### Архитектура (`v0.2.0`)

```mermaid
flowchart LR
    In["Запрос, категория, регион"] --> R["Маршрутизатор скидок<br/>(bs deals / MCP: deals)"]
    R --> CS["CheapShark API<br/>(сохраняет redirect?dealID=...)"]
    R --> RSS["OzBargain и DealNews RSS<br/>(скидки от сообщества)"]
    R --> OFF["Официальные URL предложений<br/>(/deals /offers /student-discount /sales)"]
    R --> SUB["Сабреддиты скидок<br/>(deals_subreddits)"]
    CS --> BL["Чёрный список купонных ферм<br/>(is_blocked_coupon_farm)"]
    RSS --> BL
    OFF --> BL
    BL --> PROV["Происхождение VerifiedStatus +<br/>DEAL_DISCLAIMER"]
    SUB --> PROV
    PROV --> Out["Обычный текст или --json"]
```

### Синтаксис CLI и флаги

```text
bs deals [query] [OPTIONS]
```

| Флаг | По умолчанию | Назначение |
| :--- | :--- | :--- |
| `[query]` | опционально | Ключевое слово, название игры, магазин или бренд. |
| `--category <cat>` | `general` | Категория: `general`, `tech`, `games`, `groceries`, `travel`, `student` или `tickets`. |
| `--region <code>` | нет | Необязательная подсказка региона (например, `us`, `au`, `uk`, `eu`, `in`). |
| `--limit <n>` | `15` | Максимальное количество позиций. |
| `--json` | `false` | Вывод структурированного JSON (`DealsReport`). |

### Гарантии происхождения, атрибуции и фильтрации

- **Перечисление `VerifiedStatus`:**
  - `MerchantOfficial` — официальные первичные URL акций, распродаж и студенческих скидок.
  - `CommunityReported` — ленты сообщества: OzBargain RSS, DealNews RSS и CheapShark.
  - `ExpiredReported` — предложения, помеченные истёкшими в метаданных источника.
  - `Unverified` — любой другой источник, чей статус на кассе нельзя подтвердить.
- **Чёрный список купонных ферм (`BLOCKED_COUPON_FARM_DOMAINS` / `is_blocked_coupon_farm`):** отфильтровывает ненадёжные SEO-фермы купонов, явно разрешая прозрачные агрегаторы сообщества (`ozbargain.com.au`, `dealnews.com`).
- **Атрибуция CheapShark:** всегда сохраняет обязательную ссылку перенаправления `https://www.cheapshark.com/redirect?dealID=...` (`CHEAPSHARK_REDIRECT_BASE`).
- **Обязательный дисклеймер (`DEAL_DISCLAIMER`):** каждый `DealsReport` включает явное предупреждение о том, что `bs deals` **никогда не гарантирует валидность кода на кассе**.

### Примеры

```bash
# Поиск скидок на ПК-игры через CheapShark
bs deals "elden ring" --category games --limit 10 --json

# Просмотр скидок на технику с учётом региона
bs deals "nvme ssd" --category tech --region au --limit 10

# Поиск официальных студенческих скидок и акций бренда
bs deals "github" --category student --json
```

### Инструмент MCP

Имя инструмента: `deals` (доступен в режимах `full` — 41 инструмент, `custom` и `discover` — 2 инструмента).

**Запрос:**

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

**Пример ответа (сокращённо):**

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

### Настройки `config.toml`

```toml
[features.deals]
enabled = true
```

```bash
bs config set features.deals.enabled false
```

### Лимиты запросов, безопасность и `ErrorEnvelope`

- **Бережное обращение с публичными лентами:** используются стандартные RSS и CheapShark JSON без API-ключей.
- **Защита SSRF:** все исходящие запросы проверяются на SSRF, включая редиректы.
- **Самовосстанавливающийся `ErrorEnvelope`:** неподдерживаемые категории возвращают подсказку `hint` и `retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported deals category 'cars'",
  "hint": "Use one of: general, tech, games, groceries, travel, student, tickets.",
  "retry_example": "bs deals \"laptop\" --category tech --limit 10 --json"
}
```

- **BYOK и авторизация:** API-ключи, аккаунты и cookies не требуются.

### Честные границы работы без ключей

- **Никогда не гарантирует валидность на кассе:** каждый отчёт содержит `DEAL_DISCLAIMER` и явный `VerifiedStatus`.
- **Без спама SEO-ферм купонов:** домены из `BLOCKED_COUPON_FARM_DOMAINS` исключаются.
- **Сохраняет редиректы CheapShark:** обязательные ссылки `cheapshark.com/redirect?dealID=...` не вырезаются и не переписываются.

### Частые вопросы

**Гарантирует ли `bs deals`, что промокод сработает при оплате?**
Нет. Акции быстро заканчиваются и зависят от региона, корзины и статуса аккаунта. `bs deals` указывает происхождение (`VerifiedStatus`) и никогда не гарантирует валидность на кассе.

**Почему OzBargain и DealNews разрешены, а купонные фермы заблокированы?**
`ozbargain.com.au` и `dealnews.com` — прозрачные ленты сообщества с признаками истечения сроков, тогда как SEO-фермы регулярно публикуют выдуманные или устаревшие коды.

**Как `bs deals` обрабатывает ссылки CheapShark?**
Он сохраняет обязательный URL перенаправления CheapShark `https://www.cheapshark.com/redirect?dealID=...` без изменений.
