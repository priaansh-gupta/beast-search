# 优惠与折扣码（`bs deals`）

**优惠与折扣码**（`bs deals`）聚合 CheapShark、OzBargain RSS、DealNews RSS、官方 `/deals`/`/offers`/`/student-discount`/`/sales` 页面以及精选 Reddit 优惠社区——并内置严格的 **SEO 假券站黑名单** 与显式 **`VerifiedStatus` 来源标注**。

返回 [文档索引](README.md) · [购物与商品查询](shop.md) · [免费额度与积分](../../../docs/free.md) · [社区](../../../docs/communities.md) · [Reddit](../../../docs/reddit.md)

## 第 1 部分 — 功能概览

在网上搜优惠码，往往会掉进堆满失效或编造“立减 70%”折扣码的 SEO 垃圾站。这不仅浪费时间，还会让 AI 助手误导用户以为结账一定能省钱。

`bs deals` 通过**严格来源标记与假券站黑名单**解决这一问题。它查询透明的公开优惠源（CheapShark 游戏优惠并保留必需的 `cheapshark.com/redirect?dealID=...` 跳转链接，OzBargain 与 DealNews 社区 RSS），生成商家官方活动页地址（`/deals`、`/offers`、`/student-discount`、`/sales`），并推荐相关 Reddit 优惠版块。每条记录都附带 `VerifiedStatus` 与 `DEAL_DISCLAIMER`，明确提醒**不保证结账一定可用**。

## 第 2 部分 — 技术参考

### 架构图（`v0.2.0`）

```mermaid
flowchart LR
    In["关键词 / 分类 / 地区"] --> R["Deals 路由<br/>(bs deals / MCP: deals)"]
    R --> CS["CheapShark API<br/>(保留 redirect?dealID=...)"]
    R --> RSS["OzBargain & DealNews RSS<br/>(社区上报优惠)"]
    R --> OFF["官方活动页<br/>(/deals /offers /student-discount /sales)"]
    R --> SUB["Reddit 优惠版块<br/>(deals_subreddits)"]
    CS --> BL["假券站黑名单<br/>(is_blocked_coupon_farm)"]
    RSS --> BL
    OFF --> BL
    BL --> PROV["VerifiedStatus 来源 +<br/>DEAL_DISCLAIMER"]
    SUB --> PROV
    PROV --> Out["纯文本或 --json"]
```

### CLI 语法与参数

```text
bs deals [query] [OPTIONS]
```

| 参数 | 默认值 | 说明 |
| :--- | :--- | :--- |
| `[query]` | 可选 | 关键词、游戏名、商店名或品牌筛选。 |
| `--category <cat>` | `general` | 分类：`general`、`tech`、`games`、`groceries`、`travel`、`student` 或 `tickets`。 |
| `--region <code>` | 无 | 可选地区提示（如 `us`、`au`、`uk`、`eu`、`in`）。 |
| `--limit <n>` | `15` | 返回的最大优惠条数。 |
| `--json` | `false` | 输出结构化 JSON（`DealsReport`）。 |

### 示例

```bash
bs deals "elden ring" --category games --limit 10 --json
bs deals "nvme ssd" --category tech --region au --limit 10
bs deals "github" --category student --json
```

### 来源与边界说明

- **`VerifiedStatus`：** `MerchantOfficial`（商家官方页）、`CommunityReported`（社区源）、`ExpiredReported`（已标记过期）、`Unverified`（未核实）。
- **假券站屏蔽：** `BLOCKED_COUPON_FARM_DOMAINS` 自动过滤低信誉 SEO 优惠站，同时保留 `ozbargain.com.au` 与 `dealnews.com`。
- **MCP 工具：** `deals` 已注册在 `full`（`41` 个工具）、`custom` 与 `discover`（`2` 个工具）模式中。
- **零必需 API 密钥：** 无需账号、Cookie 或付费密钥。

[文档索引](README.md) · [主页](../../../README.md)
