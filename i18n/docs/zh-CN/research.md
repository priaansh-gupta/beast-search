# Beast Search `research`：零 LLM 多角度深度研究

`bs research` 在网页搜索与学术论文 API 上执行递归多角度研究，使用域名多样性倒数排名融合（RRF）对来源排序，用 BM25 压缩上下文，并在不调用任何 LLM API 的情况下输出带 `[1]..[N]` 内联引用的证据包。

## 第一部分 — 产品概览

深度研究产品通常会将你锁定在按月订阅中，或者仅为了收集与去重来源就消耗大量 LLM Token 预算。大多数时候，你已经拥有好用的助手或自己的判断力；你真正需要的，是一份来自多样化域名、已排序且可直接引用的证据包。

`bs research` 是一款开源、免 API 密钥、带引用的深度研究 CLI。它会将问题扩展为多个搜索角度，可选扇出至免费学术索引（arXiv、Europe PMC 与 OpenAlex），用倒数排名融合（RRF）合并结果，限制单一域名可贡献的页面数量，并用 BM25 压缩段落以适配你的 Token 预算。每段摘录都附带 `[1]..[N]` 内联引用。

工程师、分析师、学生与 AI Agent 希望在单个 Rust 二进制文件中本地生成可复现、可验证的简报时，会使用 `bs research`——将资料收集与综合推理分离，彻底摆脱黑盒订阅锁定。

## 第二部分 — 技术参考

### 架构图

```mermaid
flowchart LR
    Q["研究问题 (depth 1..=3)"] --> ROUTER["零 LLM 查询扩展与意图/时间窗过滤"]
    ROUTER --> WEB["元搜索 (bs-search)"]
    ROUTER --> ACAD["学术扇出 (arXiv, Europe PMC, OpenAlex)"]
    WEB --> RRF["域名多样性 RRF (--per-domain)"]
    ACAD --> RRF
    RRF --> BM25["BM25 段落压缩 (--budget-tokens)"]
    BM25 --> OUT["带 [1]..[N] 引用的证据包"]
```

### CLI 语法与参数

```bash
bs research <QUERY> [--depth <1..=3>] [--per-domain <N>] \
  [--no-academic] [--json] [--budget-tokens <N>]
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `<QUERY>` | 必填 | 研究问题或主题。 |
| `--depth <N>` | `1` | 递归扩展深度（`1..=3`）。 |
| `--per-domain <N>` | `2` | 每个域名保留的最大引用来源数。 |
| `--no-academic` | `false` | 禁用学术论文扇出（arXiv、Europe PMC、OpenAlex）。 |
| `--budget-tokens <N>` | `8000` | 全局压缩参数，控制研究结果压缩后的 Token 预算。 |
| `--json` | `false` | 输出结构化 JSON 而非格式化 Markdown。 |

### MCP 工具与 JSON 示例

`research` 在 `full`、`discover` 与 `custom` MCP 模式下可用。

```json
{
  "name": "research",
  "arguments": {
    "query": "WebAssembly component model WASI 0.2 adoption",
    "depth": 2,
    "budget_tokens": 6000,
    "per_domain": 2,
    "academic": true,
    "window": "1y"
  }
}
```

其他 MCP 日期与来源过滤器：`window`（`24h`、`7d`、`30d`、`1y`）、`from`（`YYYY-MM-DD`）、`to`（`YYYY-MM-DD`）、`ago`（`7d`、`2w`、`3m`）、`span`（`2024..2025`）以及 `sources`。

示例输出（节选）：

```markdown
## Evidence Pack: WebAssembly component model WASI 0.2 adoption

WASI 0.2 stabilized the component model interfaces for CLI and HTTP workloads [1].
Tooling across Rust and Go now targets preview2 components directly [2].

### Sources
[1] WASI 0.2 Release Notes — https://wasi.dev/
[2] Component Model Book — https://component-model.bytecodealliance.org/
```

### `config.toml` 开关

```toml
[features.research]
enabled = true  # 启用 bs research
papers = true   # 启用 bs papers
dataset = true  # 启用 bs dataset
books = true    # 启用 bs books
```

### 缓存、限流与自愈错误

- 递归深度严格限制在 `1..=3`，防止失控扇出。
- `--per-domain`（默认 `2`）防止单一 SEO 农场或百科站垄断参考文献。
- `--budget-tokens`（默认 `8000`）在内容进入 LLM 上下文窗口前限制压缩输出大小。

自愈错误信封示例（`--json`）：

```json
{
  "error": "empty query",
  "why": "research requires a non-empty question or topic.",
  "suggestion": "Provide a research topic after `bs research`.",
  "example": "bs research \"QUIC congestion control\" --depth 2 --per-domain 2"
}
```

### 诚实的免密钥边界

`bs research` 不使用任何 LLM 或付费搜索 API。它产出的是已排序、带引用的摘录集合，而非由生成式模型撰写的散文报告。请将其输出与你的本地助手或 AI 模型配合使用以综合得出结论，并直接对照 `[1]..[N]` 原始链接核实关键事实。

### 常见问题

**`bs research` 需要 OpenAI 或 Anthropic 密钥吗？**
不需要。它在本地执行零 LLM 的查询扩展、RRF 排序与 BM25 压缩。

**它默认查询哪些学术来源？**
arXiv、Europe PMC 与 OpenAlex。传入 `--no-academic`（或在 MCP 中设置 `"academic": false`）可禁用学术扇出。

**如何限制来自同一网站的结果数量？**
使用 `--per-domain 2`（或 `1` 以获得最大域名多样性）。

返回 [文档索引](README.md)。
