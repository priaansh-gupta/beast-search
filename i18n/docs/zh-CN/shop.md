# 购物与商品查询（`bs shop`）

**购物与商品查询**（`bs shop`）提供零密钥商品搜索、GTIN/EAN/UPC 条码解析、众包价格记录、实时汇率换算、确定性航班/列车比价链接，以及对受限电商平台的诚实 WAF/CAPTCHA 诊断——并配合 `bs-extract::commerce` 的纯 Rust 定点整数 `Money` 解析器与结构化商户提取器。

返回 [文档索引](README.md) · [优惠与折扣](deals.md) · [智能提取](../../../docs/extract.md) · [地图](../../../docs/maps.md) · [签证](../../../docs/visas.md)

## 第 1 部分 — 功能概览

跨国家比较价格、通过开放目录核验条码，或计算加上运费与汇率后是否真的更划算，通常需要点开大量广告聚合页并面对反爬验证墙。

`bs shop` 坚持**开放、可核验的电商数据**与**诚实报告**。它不会通过住宅代理伪造亚马逊或沃尔玛抓取价格，而是直接查询开放公共目录（Open Food Facts、Open Products Facts、Open Beauty Facts、Open Pet Food Facts、Open Prices 以及 Wikidata `wdt:P3962`），使用缓存 24 小时的 Frankfurter FX 汇率换算货币，并为航班与列车生成干净、无返佣杂质的标准比价链接。遇到受防火墙保护的电商 URL 时，会如实返回 `blocked_waf` 或 `captcha_required`。

在直接读取独立站（如 Shopify、WooCommerce 或输出 JSON-LD `Product`/`Offer`/`AggregateOffer` 的网站）时，`bs-extract::commerce` 使用定点整数 `Money` 运算（零 `f64` 精度误差），计算含运费落地价与单位价（`per_100g`、`per_kg`、`per_100ml`、`per_l`、`per_count`），并严格把全新（`New`）商品排在翻新/二手商品之前。

## 第 2 部分 — 技术参考

### 架构图（`v0.2.0`）

```mermaid
flowchart LR
    In["关键词 / 条码 / 路线"] --> R["Shop 路由<br/>(bs shop / MCP: shop)"]
    R -->|"--kind product"| OF["Open Food / Products /<br/>Beauty / Pet Food Facts"]
    R -->|"--kind barcode"| BC["Open Facts + Open Prices +<br/>Wikidata wdt:P3962 + 可选 UPCITEMDB_KEY"]
    R -->|"--kind flights / trains"| TR["确定性比价链接<br/>(source_type: comparison_link)"]
    R -->|"受限站点检查"| WAF["detect_gated_marketplace<br/>(blocked_waf / captcha_required)"]
    OF --> FX["Frankfurter FX<br/>(24h FileCache, 离线降级为 None)"]
    BC --> FX
    FX --> COMM["bs-extract::commerce<br/>(定点 Money, JSON-LD, Shopify, Woo)"]
    TR --> Out["纯文本或 --json"]
    WAF --> Out
    COMM --> Out
```

### CLI 语法与参数

```text
bs shop <query> [OPTIONS]
```

| 参数 | 默认值 | 说明 |
| :--- | :--- | :--- |
| `<query>` | 必填 | 商品关键词、GTIN/EAN/UPC 条码、电商 URL 或航班/列车路线。 |
| `--kind <kind>` | `product` | 查询模式：`product`、`barcode`、`flights` 或 `trains`。 |
| `--country <code>` | 无 | 可选 ISO 国家代码过滤。 |
| `--currency <code>` | 无 | 目标 ISO 货币代码（如 `USD`、`EUR`、`INR`、`JPY`）。 |
| `--limit <n>` | `10` | 返回的最大商品或价格条数。 |
| `--json` | `false` | 输出结构化 JSON（`ShopReport`）。 |

### 示例

```bash
bs shop "oat milk" --kind product --currency USD --limit 5 --json
bs shop 3017620422003 --kind barcode --currency EUR --json
bs shop "NYC to LON" --kind flights --json
bs shop "LON to PAR" --kind trains --json
```

### 诚实边界与安全

- **不绕过 WAF/CAPTCHA：** 对 `amazon.*`、`walmart.com`、`target.com`、`ebay.*`、`flipkart.com`、`aliexpress.com`、`shopping.google.com` 等受限站点仅报告 `blocked_waf` / `captcha_required`。
- **零必需 API 密钥：** Open Facts、Open Prices、Wikidata 与 Frankfurter FX 均为零密钥；`UPCITEMDB_KEY` 仅作可选扩展。
- **MCP 工具：** `shop` 已注册在 `full`（`41` 个工具）、`custom` 与 `discover`（`2` 个工具）模式中。

[文档索引](README.md) · [主页](../../../README.md)
