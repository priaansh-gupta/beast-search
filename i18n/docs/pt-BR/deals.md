# Ofertas e cupons (`bs deals`)

> <!-- v0.5.0-sync -->**Nota de sincronização `v0.5.0`:** Atualizado para MSRV `1.101`, `14` crates em Rust seguro, MCP de ferramenta única `bs_run` (`53` ações canônicas, `markets` #53), `1` skill unificada + `7` referências e `5,099` testes Rust / `5,170` no total. Consulte a referência canônica em [docs/README.md](../../../docs/README.md).

**Ofertas e cupons** (`bs deals`) encontra promoções de fontes verificadas e páginas oficiais de lojistas no CheapShark, RSS do OzBargain, RSS do DealNews, URLs próprias `/deals`/`/offers`/`/student-discount`/`/sales` e comunidades selecionadas do Reddit — com uma **lista de bloqueio rigorosa de fazendas de cupons SEO** e **procedência `VerifiedStatus` explícita** em cada item.

Voltar ao [Índice de Documentação](../../../docs/README.md) · [Compras e busca de produtos](shop.md) · [Camadas gratuitas e créditos](../../../docs/free.md) · [Comunidades](../../../docs/communities.md) · [Reddit](../../../docs/reddit.md)

## Parte 1 — Visão geral do produto

Procurar um código de cupom na internet normalmente leva você a fazendas de spam cheias de códigos vencidos ou inventados. Isso desperdiça tempo e destrói a confiança — especialmente quando um assistente de IA promete desconto no checkout com base em trechos desatualizados.

O Beast Search filtra fazendas de cupons antes mesmo de os resultados chegarem até você. Ele reúne feeds públicos transparentes, aponta diretamente para páginas oficiais de promoções e descontos estudantis dos lojistas e rotula cada oferta com procedência clara — sem nunca afirmar que um desconto é garantido antes de você conferir no checkout.

Para quem é:

- **Gamers de PC e compradores de tecnologia** acompanhando descontos ao vivo reportados pela comunidade com links de origem transparentes.
- **Estudantes e compradores econômicos** encontrando promoções oficiais e descontos estudantis sem spam de cupons.
- **Assistentes de IA** retornando feeds de ofertas claramente rotulados sem prometer códigos não verificados.

---

## Parte 2 — Referência técnica

### Arquitetura (`v0.2.0`)

```mermaid
flowchart LR
    In["Consulta, categoria, região"] --> R["Deals Router<br/>(bs deals / MCP: deals)"]
    R --> CS["API CheapShark<br/>(preserva redirect?dealID=...)"]
    R --> RSS["RSS OzBargain & DealNews<br/>(ofertas da comunidade)"]
    R --> OFF["URLs oficiais de ofertas<br/>(/deals /offers /student-discount /sales)"]
    R --> SUB["Subreddits de ofertas do Reddit<br/>(deals_subreddits)"]
    CS --> BL["Bloqueio de fazendas de cupons<br/>(is_blocked_coupon_farm)"]
    RSS --> BL
    OFF --> BL
    BL --> PROV["Procedência VerifiedStatus +<br/>DEAL_DISCLAIMER"]
    SUB --> PROV
    PROV --> Out["Texto simples ou --json"]
```

### Sintaxe da CLI e flags

```text
bs deals [query] [OPTIONS]
```

| Flag | Padrão | Finalidade |
| :--- | :--- | :--- |
| `[query]` | opcional | Palavra-chave, título de jogo, loja ou filtro de marca. |
| `--category <cat>` | `general` | Categoria: `general`, `tech`, `games`, `groceries`, `travel`, `student` ou `tickets`. |
| `--region <code>` | nenhum | Dica opcional de região (ex.: `us`, `au`, `uk`, `eu`, `in`). |
| `--limit <n>` | `15` | Número máximo de ofertas a retornar. |
| `--json` | `false` | Emite saída JSON estruturada (`DealsReport`). |

### Garantias de procedência, atribuição e bloqueio

- **Enum `VerifiedStatus`:**
  - `MerchantOfficial` — URLs próprias oficiais de ofertas, liquidações ou descontos estudantis.
  - `CommunityReported` — Feeds comunitários como OzBargain RSS, DealNews RSS e CheapShark.
  - `ExpiredReported` — Ofertas marcadas como expiradas nos metadados de origem.
  - `Unverified` — Qualquer outra fonte cuja validade no checkout não possa ser confirmada.
- **Lista de bloqueio de fazendas de cupons (`BLOCKED_COUPON_FARM_DOMAINS` / `is_blocked_coupon_farm`):** Remove fazendas SEO de baixa confiança enquanto permite explicitamente agregadores comunitários transparentes (`ozbargain.com.au`, `dealnews.com`).
- **Atribuição CheapShark:** Sempre preserva a URL de redirecionamento obrigatória `https://www.cheapshark.com/redirect?dealID=...` (`CHEAPSHARK_REDIRECT_BASE`).
- **Aviso obrigatório (`DEAL_DISCLAIMER`):** Todo `DealsReport` inclui um aviso explícito informando que `bs deals` **nunca garante validade no checkout**.

### Exemplos

```bash
# Search PC game deals via CheapShark
bs deals "elden ring" --category games --limit 10 --json

# Browse tech deals with region context
bs deals "nvme ssd" --category tech --region au --limit 10

# Find official student discount and offer pages for a brand
bs deals "github" --category student --json
```

### Ferramenta MCP

Nome da ferramenta: `deals`, disponível nos modos `full` (41 ferramentas), `custom` e `discover` (2 ferramentas).

**Requisição:**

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

**Resposta de exemplo (abreviada):**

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

### Controles no `config.toml` (Personalização)

```toml
[features.deals]
enabled = true
```

```bash
bs config set features.deals.enabled false
```

### Limites de taxa, segurança e `ErrorEnvelope` autorreparável

- **Feeds públicos educados:** Usa feeds RSS públicos padrão e endpoints JSON da CheapShark sem exigir chaves de API.
- **Proteção SSRF:** Todas as requisições de saída aplicam validação SSRF e revalidação de redirecionamentos.
- **`ErrorEnvelope` autorreparável:** Categorias não suportadas emitem um envelope acionável com `hint` e `retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported deals category 'cars'",
  "hint": "Use one of: general, tech, games, groceries, travel, student, tickets.",
  "retry_example": "bs deals \"laptop\" --category tech --limit 10 --json"
}
```

- **Notas de BYOK e autenticação:** Zero chaves de API, contas ou cookies necessários.

### Limites honestos sem chaves

- **Nunca garante validade no checkout:** Todo relatório traz `DEAL_DISCLAIMER` e procedência `VerifiedStatus` explícita.
- **Sem fazendas de cupons SEO:** Domínios em `BLOCKED_COUPON_FARM_DOMAINS` são excluídos.
- **Preserva redirecionamentos CheapShark:** Links obrigatórios `cheapshark.com/redirect?dealID=...` nunca são removidos ou reescritos.

### Perguntas frequentes

**`bs deals` garante que um código de cupom funciona no checkout?**
Não. Ofertas expiram rapidamente e dependem de região, elegibilidade do carrinho e status da conta. `bs deals` informa a procedência (`VerifiedStatus`) e nunca afirma validade no checkout.

**Por que OzBargain e DealNews são permitidos enquanto fazendas de cupons são bloqueadas?**
`ozbargain.com.au` e `dealnews.com` são feeds comunitários transparentes com sinais de expiração, enquanto fazendas SEO publicam rotineiramente códigos falsos ou vencidos.

**Como `bs deals` lida com links do CheapShark?**
Ele preserva textualmente a URL obrigatória `https://www.cheapshark.com/redirect?dealID=...`.
