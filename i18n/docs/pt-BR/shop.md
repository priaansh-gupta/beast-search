# Compras e busca de produtos (`bs shop`)

> <!-- v0.5.0-sync -->**Nota de sincronização `v0.5.0`:** Atualizado para MSRV `1.101`, `14` crates em Rust seguro, MCP de ferramenta única `bs_run` (`53` ações canônicas, `markets` #53), `1` skill unificada + `7` referências e `5,099` testes Rust / `5,170` no total. Consulte a referência canônica em [docs/README.md](../../../docs/README.md).

**Compras e busca de produtos** (`bs shop`) executa busca de produtos sem chaves, resolução de códigos de barras GTIN/EAN/UPC, observações de preços colaborativas, conversão de câmbio em tempo real, links determinísticos de comparação de voos/trens e diagnósticos honestos de WAF/CAPTCHA para marketplaces restritos — combinados ao parser `Money` de ponto fixo em Rust puro e aos extratores estruturados de lojas do `bs-extract::commerce`.

Voltar ao [Índice de Documentação](../../../docs/README.md) · [Ofertas e cupons](deals.md) · [Extração inteligente](extract.md) · [Mapas](../../../docs/maps.md) · [Vistos](../../../docs/visas.md)

## Parte 1 — Visão geral do produto

Comparar preços entre países, conferir um código de barras em catálogos abertos de nutrição/produtos ou verificar se uma oferta realmente sai mais barata após frete e conversão de moeda geralmente significa navegar em agregadores cheios de anúncios e enfrentar bloqueios anti-bot.

`bs shop` foca em **dados comerciais abertos e verificáveis** e em **relatórios honestos**. Em vez de forjar preços extraídos de grandes varejistas bloqueados atrás de proxies residenciais, ele consulta catálogos públicos abertos, observações colaborativas de preços e registros globais de códigos de barras, converte moedas com taxas de câmbio ao vivo e monta links limpos de comparação para voos e trens. Quando você aponta para um marketplace restrito, ele avisa honestamente em vez de retornar resultados enganosos.

Ao ler páginas de lojas diretamente, o Beast Search calcula preços finais e unitários exatos com matemática monetária segura contra erros de arredondamento e mantém estritamente itens novos à frente de recondicionados ou usados.

**Quem usa `bs shop`:**
- **Consumidores e pesquisadores de ofertas** comparando produtos, códigos de barras e preços unitários em catálogos abertos e moedas diferentes.
- **Viajantes** gerando links limpos de comparação de voos e trens sem poluição de afiliados.
- **Agentes de IA e pipelines de automação** lendo preços estruturados de lojas virtuais com conversão cambial precisa.

---

## Parte 2 — Referência técnica

### Arquitetura (`v0.2.0`)

```mermaid
flowchart LR
    In["Consulta, código de barras ou rota"] --> R["Shop Router<br/>(bs shop / MCP: shop)"]
    R -->|"--kind product"| OF["Open Food / Products /<br/>Beauty / Pet Food Facts"]
    R -->|"--kind barcode"| BC["Open Facts + Open Prices +<br/>Wikidata wdt:P3962 + UPCITEMDB_KEY opcional"]
    R -->|"--kind flights / trains"| TR["Links de comparação determinísticos<br/>(source_type: comparison_link)"]
    R -->|"checagem URL restrita"| WAF["detect_gated_marketplace<br/>(blocked_waf / captcha_required)"]
    OF --> FX["Frankfurter FX<br/>(FileCache 24h, None se offline)"]
    BC --> FX
    FX --> COMM["bs-extract::commerce<br/>(Money ponto fixo, JSON-LD, Shopify, Woo)"]
    TR --> Out["Texto simples ou --json"]
    WAF --> Out
    COMM --> Out
```

### Sintaxe da CLI e flags

```text
bs shop <query> [OPTIONS]
```

| Flag | Padrão | Finalidade |
| :--- | :--- | :--- |
| `<query>` | obrigatório | Termo de busca de produto, código de barras GTIN/EAN/UPC, URL restrita ou rota de voo/trem. |
| `--kind <kind>` | `product` | Modo de consulta: `product`, `barcode`, `flights` ou `trains`. |
| `--country <code>` | nenhum | Filtro opcional de código de país ISO para consultas de produto/preço. |
| `--currency <code>` | nenhum | Código ISO da moeda de destino para conversão Frankfurter FX (ex.: `USD`, `EUR`, `INR`, `JPY`). |
| `--limit <n>` | `10` | Número máximo de resultados de produto ou preço a retornar. |
| `--json` | `false` | Emite saída JSON estruturada (`ShopReport`). |

### Fontes de dados e motor comercial em Rust puro

- **Bases Open Facts (`OpenFactsDb`):** Busca de produtos e resolução de código de barras em `Food`, `Products`, `Beauty` e `PetFood`.
- **Open Prices:** Registros colaborativos de preços reais (`OpenPriceRecord`) com metadados de loja e localização.
- **Wikidata GTIN (`wdt:P3962`):** Resolução SPARQL GTIN/EAN retornando `WikidataGtinMatch`.
- **BYOK opcional (`UPCITEMDB_KEY`):** Se `UPCITEMDB_KEY` estiver definida no ambiente, `bs shop --kind barcode` também consulta o UPCitemdb.
- **Frankfurter FX (`FxRates`):** Em cache por 24 horas (`FX_CACHE_TTL`) via `FileCache`; retorna `None` de forma segura quando offline.
- **Links profundos de viagem (`ComparisonLink`):** `--kind flights` e `--kind trains` geram URLs determinísticas de busca marcadas como `source_type: "comparison_link"` em vez de alegar tarifas raspadas ao vivo.
- **Diagnósticos de marketplaces restritos (`MarketplaceDiagnostic`):** Detecta `amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com` e `shopping.google.com` e relata orientações honestas de `blocked_waf` / `captcha_required`.
- **`bs-extract::commerce`:** Rust puro, `#![forbid(unsafe_code)]`, zero dependências Cargo extras:
  - `Money` de ponto fixo (`amount_minor: i64`, `scale: u8`, `currency: String`) com aritmética inteira verificada, conversão FX com arredondamento half-away-from-zero e suporte a moedas de 0 casas decimais (`JPY`, `KRW`).
  - `ShippingStatus` (`Free|Calculated|Unknown`), `ItemCondition` (`New|Refurbished|Used|Unknown`), `UnitMeasure` (`Kg|Gram|Liter|Milliliter|Count|Unknown`), `compute_landed_price` e `compute_unit_price`.
  - Extratores estruturados de lojas: `extract_json_ld_products` (suporta `@graph`, `Offer`, `AggregateOffer`, `UnitPriceSpecification`, `OfferShippingDetails`), `extract_shopify_products_json` (`/products.json`, `/products/{handle}.json`) e `extract_woocommerce_products_json` (`/wp-json/wc/store/v1/products`).
  - `match_offers` (`ExactGtin`, `ExactMpn`, `TitleOverlap`, `None`) e `sort_offers_best_value` (isola estritamente `New` à frente de `Refurbished`/`Used`/`Unknown`).

### Exemplos

```bash
# Search open product catalogs with currency conversion
bs shop "oat milk" --kind product --currency USD --limit 5 --json

# Resolve a barcode across Open Facts, Open Prices, and Wikidata
bs shop 3017620422003 --kind barcode --currency EUR --json

# Generate deterministic flight or train comparison links
bs shop "NYC to LON" --kind flights --json
bs shop "LON to PAR" --kind trains --json
```

### Ferramenta MCP

Nome da ferramenta: `shop`, disponível nos modos `full` (43 ferramentas), `custom` e `discover` (2 ferramentas).

**Requisição:**

```json
{
  "name": "shop",
  "arguments": {
    "query": "3017620422003",
    "kind": "barcode",
    "currency": "EUR",
    "limit": 5
  }
}
```

**Resposta de exemplo (abreviada):**

```json
{
  "query": "3017620422003",
  "kind": "barcode",
  "products": [
    {
      "barcode": "3017620422003",
      "name": "Nutella",
      "source": "open_food_facts"
    }
  ],
  "prices": [],
  "diagnostics": []
}
```

### Controles no `config.toml` (Personalização)

```toml
[features.shop]
enabled = true
```

```bash
bs config set features.shop.enabled false
```

### Limites de taxa, segurança e `ErrorEnvelope` autorreparável

- **User-Agent e cache:** Envia `beast-search/0.5.0` (`SHOP_USER_AGENT`) e mantém taxas Frankfurter FX em cache por 24 horas para reduzir carga nos servidores externos.
- **Proteção SSRF:** Todas as requisições de saída aplicam validação SSRF e revalidação de redirecionamentos.
- **`ErrorEnvelope` autorreparável:** Valores inválidos em `--kind` ou consultas vazias geram um envelope acionável com `hint` e `retry_example`:

```json
{
  "error": "config",
  "message": "Unsupported shop kind 'cars'",
  "hint": "Use one of: product, barcode, flights, trains.",
  "retry_example": "bs shop \"oat milk\" --kind product --limit 5 --json"
}
```

- **Notas de BYOK e autenticação:** Zero chaves de API obrigatórias. `UPCITEMDB_KEY` é estritamente opcional para ampliar a cobertura de códigos de barras.

### Limites honestos sem chaves

- **Sem bypass de bot/CAPTCHA:** Marketplaces restritos (`amazon.*`, `walmart.com`, `target.com`, `ebay.*`, `flipkart.com`, `aliexpress.com`, `shopping.google.com`) nunca são raspados ignorando WAFs ou CAPTCHAs; `bs shop` informa `blocked_waf` / `captcha_required` honestamente.
- **Links de viagem determinísticos:** `--kind flights` e `--kind trains` emitem URLs `source_type: "comparison_link"` em vez de tarifas ao vivo inventadas.
- **Matemática de ponto fixo:** A leitura de preços e a conversão FX usam aritmética inteira verificada `Money` em vez de aproximações em ponto flutuante.

### Perguntas frequentes

**`bs shop` faz scraping de preços da Amazon ou Walmart?**
Não. Esses domínios são protegidos por WAFs e CAPTCHAs rigorosos. `bs shop` os detecta honestamente e foca em catálogos abertos, Open Prices colaborativo, GTINs da Wikidata e JSON estruturado de lojas.

**Preciso de chave de API para consultar códigos de barras?**
Não. Open Food/Products/Beauty/Pet Food Facts, Open Prices e Wikidata `wdt:P3962` funcionam sem chave. Definir `UPCITEMDB_KEY` é opcional.

**Como itens recondicionados e usados são classificados?**
`sort_offers_best_value` isola estritamente anúncios `New` à frente de `Refurbished`, `Used` e `Unknown` para que um item usado mais barato nunca apareça como o menor preço novo.
