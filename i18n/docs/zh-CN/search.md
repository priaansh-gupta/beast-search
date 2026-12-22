# Beast Search `search` 与 `search-batch`：免密钥网页元搜索

`bs search` 会并发查询多个公开搜索引擎，返回去重后的标题、URL 与摘要，全程无需 API 密钥。`bs search-batch` 可在单次调用中依次执行最多五条查询，并分别返回每条查询的去重结果。

## 第一部分 — 产品概览

在终端或 AI 助手中获取可靠的网页链接，通常需要申请付费搜索 API 密钥、跟踪月度配额并轮换凭证。一旦单一引擎限流或返回结果稀少，脚本就会中断，Agent 工作流也会停滞。

`bs search` 是一款围绕免 API 密钥访问构建的开源网页搜索 MCP 服务器与 CLI，打包在单个 Rust 二进制文件中（`26.647 MiB`，`54.16 ms` 热启动）。只需提问一次，Beast Search 就会并发查询多个公开引擎、对重叠 URL 去重，并返回紧凑文本或结构化 JSON。在 `v0.2.0` 实测基准（`bs bench --search`）中，它以 `0.7565 s` 中位延迟和 `20.57 MiB` RSS 取得了 **`29 / 30`（`96.67%`）** 的权威域名准确率。

开发者、研究者与 AI Agent 可在调用 `bs fetch` 抓取完整正文之前，先用 `bs search` 将回答锚定在最新网页上。当需要从多个相关角度并行探索时，`bs search-batch` 可在单条命令中运行最多五条查询以减少往返开销。它可在 `AGPL-3.0-only` 许可下替代单一供应商的搜索封装，用于日常技术检索、文档发现与轻量自动化（另可通过 `CLA.md` 获取商业双许可）。

## 第二部分 — 技术参考

### 架构图

```mermaid
flowchart LR
    Q["查询 (1..=5)"] --> CLI["bs search / search-batch"]
    Q --> MCP["MCP tool: search / search_batch"]
    CLI --> ENG["MetaSearchEngine (并发引擎)"]
    MCP --> ENG
    ENG --> COOLDOWN["单引擎冷却与重试保护"]
    COOLDOWN --> DEDUP["去重与 RRF/排序"]
    DEDUP --> FMT["文本（500 字符摘要）或 JSON"]
```

### CLI 语法与参数

`bs search`：

```bash
bs search <QUERY> [--limit <1..=20>] [--json]
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `<QUERY>` | 必填 | 搜索查询字符串。 |
| `--limit <N>` | `8` | 最大返回结果数（`1..=20`）。 |
| `--json` | `false` | 输出结构化 JSON 而非纯文本。 |

`bs search-batch`：

```bash
bs search-batch <QUERY_1> [QUERY_2 ... QUERY_5] [--limit <1..=20>] [--json]
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `<QUERIES>` | 必填 | 一到五条搜索查询（`1..=5`）。 |
| `--limit <N>` | `8` | 每条查询的最大返回结果数（`1..=20`）。 |
| `--json` | `false` | 输出结构化 JSON 而非纯文本。 |

全局压缩参数（`--text-only`、`--max-chars`、`--budget-tokens`）同样适用于纯文本输出。

### 输入形式

- 标准关键词：`bs search "tokio select cancel safety"`
- 使用标准搜索语法限定域名：`bs search "async trait site:docs.rs"`
- MCP `scope` 参数：当 `scope` 类似主机名（例如 `docs.rs`）时，Beast Search 会自动在查询中追加 `site:docs.rs`。
- 不支持的 bang 语法（`!!`）会被提前拒绝并返回清晰错误，避免向上游发送无效查询。

### MCP 工具与 JSON 示例

`search` 在所有 MCP 模式（`lean`、`discover`、`full`、`custom`）下均可用。`search_batch` 在 `full`、`discover` 模式或 `custom` 模式显式列出时可用。

调用 `search`：

```json
{
  "name": "search",
  "arguments": {
    "query": "rust clap derive subcommand",
    "limit": 5,
    "scope": "docs.rs"
  }
}
```

示例输出（MCP 工具返回的纯文本）：

```text
1. clap - Rust
   https://docs.rs/clap/latest/clap/
   A simple to use, efficient, and full-featured Command Line Argument Parser.

2. Subcommand in clap - Rust
   https://docs.rs/clap/latest/clap/trait.Subcommand.html
   Parse a sub-command into a user-defined enum.
```

调用 `search_batch`：

```json
{
  "name": "search_batch",
  "arguments": {
    "queries": ["rust serde_json value", "rust toml crate docs"],
    "limit": 5
  }
}
```

### `config.toml` 开关

```toml
[features.search]
enabled = true      # 启用 bs search
batch = true        # 启用 bs search-batch
safe_search = false # 在引擎支持时优先启用安全搜索过滤
```

通过 CLI 更新：

```bash
bs config set features.search.safe_search true
```

### 缓存、限流与自愈错误

- 搜索结果数量限制在 `1..=20`（`DEFAULT_LIMIT = 8`，`MAX_LIMIT = 20`），`search_batch` 每次调用最多接受 `5` 条查询（`MAX_BATCH_QUERIES = 5`）。
- 摘要会折叠空白并截断至 `500` 个字符（`MAX_SNIPPET = 500`），确保 AI 上下文窗口输出可预期。
- 若单个上游引擎失败，其他引擎会继续工作；若所有引擎均无结果，Beast Search 会报告失败的引擎及原因。

自愈错误信封示例（`--json`）：

```json
{
  "error": "empty search query",
  "why": "search requires a non-empty query string.",
  "suggestion": "Pass a keyword or phrase after `bs search`.",
  "example": "bs search \"rust async runtime\" --limit 5"
}
```

### 诚实的免密钥边界

由于 `bs search` 免密钥查询公开搜索端点，个别引擎偶尔会对共享 IP 限流，或对过于狭窄的查询返回零结果。请适度使用 `bs search-batch`（最多 5 条查询），并配合 `bs fetch` 直接阅读权威页面。

### 常见问题

**`bs search` 需要 Google、Bing 或 Brave 的 API 密钥吗？**
不需要。它并发查询公开引擎，无需 API 密钥或注册步骤。

**`bs search-batch` 一次最多能跑多少条查询？**
每条命令最多 5 条查询，每条查询返回 1 到 20 条结果。

**如何将结果限定到单一网站？**
在 CLI 查询中使用 `site:example.com`，或在 MCP `search` 工具中传入 `"scope": "example.com"`。

返回 [文档索引](README.md)。
