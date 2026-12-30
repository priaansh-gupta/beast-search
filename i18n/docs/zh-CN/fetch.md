# Beast Search `fetch`：将网页隐匿抓取为 Markdown

`bs fetch` 使用类浏览器 TLS 指纹下载网页，必要时运行离线 QuickJS 反爬质询求解，并将 HTML 转换为干净的 Markdown、纯文本或原始 HTML。它在单一二进制文件中本地运行，无需安装无头 Chromium。

## 第一部分 — 产品概览

用普通 HTTP 客户端读取现代网页经常失败：站点会返回反爬拦截页、用导航栏和广告包裹正文，或迫使你为了几段文档就启动沉重的无头浏览器进程。

`bs fetch` 是一款基于 Rust 原生 TLS 指纹模拟的无头浏览器替代方案。它打包在单个 `26.647 MiB` 二进制文件中（`54.16 ms` 热启动），在服务端支持时优先协商 Markdown 响应，自动剔除菜单与样板噪音，并在沙盒化的 QuickJS 运行时中离线求解受支持的 JavaScript 检测。在 `v0.2.0` 实测基准（`bs bench --bots`）中，它以 `1.4579 s` 中位延迟和 `41.42 MiB` RSS 通过了 **`44 / 61`（`72.13%`）** 个反爬保护站点。

写作者、工程师与 AI Agent 可用它从文档、博客和公开论坛提取干净的 Markdown，而无需安装 Chromium 或按页付费。对于扫描件或图片密集型页面，还可选接入本地 AI OCR 与视觉 Sidecar 钩子（`compact_extract`、`ocr_mobile`、`vision_model`）——默认严格关闭，无内置模型权重，并自动回退至纯 Rust 管线。

## 第二部分 — 技术参考

### 架构图

```mermaid
flowchart LR
    URL["目标 URL (http / https)"] --> SSRF["SSRF guard (bs-core)"]
    SSRF --> TLS["隐匿 TLS 抓取 (safari/chrome/firefox/edge)"]
    TLS --> CHK{"遇到反爬质询?"}
    CHK -- "是" --> QJS["离线 QuickJS 求解器 (bs-challenge)"]
    CHK -- "否" --> EXT["bs-extract (HTML 转 md/text/html)"]
    QJS --> EXT
    EXT --> AI{"可选 local_ai sidecar?"}
    AI -- "关闭（默认）/ 缺失" --> CACHE["PageCache (16 pages, 4 MiB, 5m TTL)"]
    AI -- "已配置" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> CACHE
    CACHE --> OUT["分块输出 (40,000 字符/块)"]
```

### CLI 语法与参数

```bash
bs fetch <URL> [--format <md|text|html>] [-s|--css <SELECTOR>] \
  [--impersonate <safari|chrome|firefox|edge|random|none>] \
  [--no-fallbacks] [--no-challenges] [--timeout <MS>] \
  [--raw] [--outline] [--no-links] [--json]
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `<URL>` | 必填 | 目标 `http://` 或 `https://` URL。 |
| `--format <FMT>` | `md` | 输出格式（`md`、`markdown`、`text` 或 `html`）。 |
| `-s`, `--css <SEL>` | 无 | 可选 CSS 选择器，用于提取匹配元素。 |
| `--impersonate <PROF>` | `safari` | 浏览器 TLS 指纹模拟（`safari`、`chrome`、`firefox`、`edge`、`random`、`none`）。 |
| `--no-fallbacks` | `false` | 被拦截时禁用链接预览回退 User-Agent。 |
| `--no-challenges` | `false` | 禁用离线 QuickJS 反爬质询求解。 |
| `--timeout <MS>` | `30000` | 总抓取超时时间（毫秒）。 |
| `--raw` | `false` | 禁用 Markdown 协商与内容裁剪。 |
| `--outline` | `false` | 在顶部前置带字符偏移量的 H1-H3 标题大纲。 |
| `--no-links` | `false` | 去除超链接目标 URL，仅保留锚文本。 |
| `--json` | `false` | 输出结构化 JSON 而非格式化文本。 |

### 输入形式

- 完整 HTTP/HTTPS URL：`bs fetch https://example.com/docs`
- 使用 CSS 选择器定向提取：`bs fetch https://example.com -s "article main"`
- MCP 长页面分页读取：传入上一块末尾返回的 `offset`，即可直接从缓存读取下一个 `40,000` 字符切片而无需重新抓取。

### MCP 工具与 JSON 示例

`fetch` 在 `lean`、`discover`、`full` 与 `custom` MCP 模式下均可用。在 `lean` 模式下，除非开启 `--extended-params`（会增加 `format` 与 `css_selector`），否则仅暴露 `url` 与 `offset`。在 `full` 与 `custom` 模式下，还会暴露 `raw`、`outline`、`no_links` 与 `max_chars`。

```json
{
  "name": "fetch",
  "arguments": {
    "url": "https://example.com/guide",
    "offset": 0,
    "format": "markdown",
    "outline": true
  }
}
```

示例输出：

```markdown
# Example Guide
Source: https://example.com/guide

## Outline
- H1 Example Guide (offset 0)
- H2 Installation (offset 142)

## Installation
Install the single binary and run `bs --help`.
```

### `config.toml` 开关

```toml
[features.fetch]
enabled = true            # 启用 bs fetch
extract = true            # 启用 bs extract
map = true                # 启用 bs map
crawl = true              # 启用 bs crawl
offline_challenges = true # 启用离线 QuickJS 质询求解
```

### 缓存、限流与自愈错误

- MCP `fetch` 将提取后的页面存入按字节限制的内存 LRU 缓存（`KEPT_PAGES = 16`，`MAX_CACHE_BYTES = 4 MiB`，`PAGE_TTL = 5 minutes`）。
- 缓存键包含 `url`、`format`、`outline`、`prune`、`no_links` 与 `max_chars`。携带 `css_selector` 的请求会绕过缓存。
- 响应按最多 `40,000` 字符（`PAGE_CHARACTERS = 40_000`）分块返回，并附带用于续读的 `offset` 指针。
- 并发 MCP 工具调用限制为同时 4 个（`WORK_CONCURRENCY = 4`）。

自愈错误信封示例（`--json`）：

```json
{
  "error": "unsupported --impersonate 'opera'",
  "why": "The requested TLS impersonation profile is not recognized.",
  "suggestion": "Choose one of: safari, chrome, firefox, edge, random, none.",
  "example": "bs fetch https://example.com --impersonate chrome"
}
```

### 可选本地 AI Sidecar 钩子（`Vision, OCR & Embeddings`）

`bs-core` 内置纯 Rust、零 C FFI 的 Sidecar 钩子（`local_ai`），用于可选的 **Vision, OCR & Embeddings** 工作流：

- **`compact_extract`** — 分层切片（`low`：2–4 层，`medium`：10–16 层，`high`：20 层），用于提取、稠密向量嵌入与路由。
- **`ocr_mobile`** — 移动端 ONNX OCR 包（或在 `low` 档使用 fast/tiny OCR）。
- **`vision_model`** — 视觉 OCR 与场景描述（在 `high` 档启用）。

本地 AI 默认处于 `tier = "off"`，**无内置模型权重**、**无自动下载**、**无 C FFI**。若未启用或配置的 Sidecar 二进制缺失，Beast Search 会返回 `LocalAiOutcome::Fallback` 并无缝继续使用纯 Rust 的 `bs-extract` / `BM25F` 管线。配置项详见 [config.md](../../../docs/config.md)。

### 诚实的免密钥边界

`bs fetch` 不会在真实浏览器引擎中执行完整的单页 Web 应用，也不会绕过交互式 CAPTCHA 或付费登录墙。当站点需要完整 DOM 运行时或登录会话时，可在 MCP 中传入可选外部 CDP 端点（`bs mcp --cdp-url ws://...`），或在支持的地方显式导出 Cookie。

### 常见问题

**`bs fetch` 会安装 Chromium 或 Playwright 吗？**
不会。它使用原生 Rust TLS 指纹模拟与内置离线 QuickJS 质询求解器。

**在 MCP 中如何读取超长网页而不撑爆上下文？**
使用 `offset: 0` 调用 `fetch`。每次响应最多返回 40,000 字符，并给出下一个 `offset` 以便从 5 分钟 LRU 缓存中续读。

**`--raw` 会改变什么？**
它会跳过 Markdown 内容协商与启发式正文裁剪，直接返回未裁剪的提取输出。

返回 [文档索引](README.md)。
