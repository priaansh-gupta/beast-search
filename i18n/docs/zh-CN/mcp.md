# Beast Search MCP 服务器（`bs mcp`）

`bs mcp` 通过 `stdio`（默认）或 Streamable HTTP（`/mcp`）将 Beast Search 暴露为模型上下文协议（MCP）服务器。它支持四种暴露模式（`lean`、`discover`、`full` 与 `custom`），覆盖 **39 个工具**，让编程助手在紧凑的上下文预算内依然能触达所有网页、开发、研究与本地能力。

## 第一部分 — 产品概览

MCP 工具膨胀是消耗 AI 助手上下文窗口最常见的方式之一：每轮对话塞入数十个冗长的 JSON Schema，用户还没提问就会白白烧掉数千个 Token。团队最终不得不为了给代码腾空间而禁用实用工具。

`bs mcp` 在单个 `26.647 MiB` Rust 二进制文件（`54.16 ms` 热启动、`0` 个 `unsafe` 块、`0` 个 CVE）中提供四个清晰的暴露层级，彻底解决上下文膨胀：

- **`discover`（2 个路由工具 — `search_tools` + `call_tool`）：** `1,022` RPC 字符（`941` 工具 JSON，`~235` Token）—— 相比 `full` 节省 **`-96.3%`**。覆盖全部 39 个工具的动态发现元路由器。
- **`lean`（2 个核心工具 — `search` + `fetch`）：** `1,033` RPC 字符（`989` 工具 JSON，`~247` Token）。
- **`full --compact-schemas`（39 个工具）：** `12,952` RPC 字符（`12,871` 工具 JSON，`~3,218` Token）—— 相比 `full` 节省 **`-49.7%`**。
- **`full`（39 个工具）：** `25,680` RPC 字符（`25,599` 工具 JSON，`~6,400` Token 基准）。

对于开发者、团队与自托管 Agent 运行器，它用单一本地 MCP 服务器替代了多容器云端 API 桥接器，并内置自愈 `ErrorEnvelope` 响应与超大输出的自动溢出文件截断保护。

## 第二部分 — 技术参考

### 架构图

```mermaid
flowchart LR
    A["MCP 宿主 (IDE / Agent)"] --> B{"传输方式"}
    B -- "stdio（默认）" --> C["serve_stdio"]
    B -- "--http (/mcp)" --> D["serve_http (axum)"]
    D --> E["Auth / Host / Origin + 限流 (120/60s)"]
    C --> F["McpServer (4 种暴露模式)"]
    E --> F
    F -- "lean (1,033 chars)" --> G["search + fetch"]
    F -- "discover (1,022 chars, -96.3%)" --> H["search_tools + call_tool"]
    F -- "full (39 tools, 25,680 / 12,952 compact)" --> I["全部 39 个工具"]
    F -- "custom" --> J["--tools / config.toml"]
    G --> K["Work Semaphore (4) + PageCache (16 / 4 MiB / 5m TTL)"]
    H --> K
    I --> K
    J --> K
    K --> L["工具 crate + 溢出文件保护 (<=8 MiB/文件)"]
    L --> M["出错时返回自愈 ErrorEnvelope"]
```

### 完整 CLI 语法与参数

```text
bs mcp [OPTIONS]
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
| `--http` | `false` | 通过 Streamable HTTP（`POST /mcp`）提供服务，而非 `stdio`。 |
| `--host <HOST>` | `127.0.0.1` | `--http` 的绑定主机。 |
| `--port <PORT>` | `8080` | `--http` 的绑定端口。 |
| `--auth-token <TOKEN>` | 环境变量 `BEAST_MCP_AUTH_TOKEN` | `--http` 的共享 Bearer Token。 |
| `--allowed-host <HOST>` | 无 | 用于 DNS 重绑定防护的允许 `Host` 请求头（可重复）。 |
| `--no-auth` | `false` | 允许在非回环接口上以无鉴权方式运行 `--http`。 |
| `--mode <MODE>` | `lean` | 工具配置档：`lean`、`discover`、`full` 或 `custom`。 |
| `--compact-schemas` | `false` | 从 `tools/list` 与懒加载发现 Schema 中剥离冗长描述与注解。 |
| `--tools <LIST>` | 无 | 逗号分隔的启用 MCP 工具列表（配合 `--mode custom` 使用）。 |
| `--extended-params` | `false` | 在 `lean` 模式下为 `fetch` 暴露 `format` 与 `css_selector`。 |
| `--wrap-untrusted` | `false` | 用显式的提示词注入边界标签包裹外部不可信工具响应。 |
| `--no-fallbacks` | `false` | 被拦截时禁用链接预览回退 User-Agent。 |
| `--cdp-url <WS_URL>` | 无 | 可选的外部 Chromium WebSocket CDP 端点（`ws://...`）。 |

全局压缩参数同样适用于 `bs mcp`：`--text-only`、`--max-chars <N>` 与 `--budget-tokens <N>`。

常用示例：

```bash
# 默认 lean 模式 stdio 服务器（search + fetch）
bs mcp

# 2 工具渐进式发现路由器 + 紧凑 Schema
bs mcp --mode discover --compact-schemas

# 通过 stdio 暴露自定义子集
bs mcp --mode custom --tools search,fetch,docs,pkg,research

# 带 Bearer 鉴权与 Host 白名单的 Streamable HTTP
BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080
```

### MCP 模式与可复制 JSON

在 `discover` 模式下，`tools/list` 仅暴露 `call_tool` 与 `search_tools`。

`search_tools` 请求示例：

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "search_tools",
    "arguments": {
      "query": "docs",
      "category": "dev",
      "include_schema": true,
      "limit": 5
    }
  }
}
```

`call_tool` 请求示例：

```json
{
  "jsonrpc": "2.0",
  "id": 2,
  "method": "tools/call",
  "params": {
    "name": "call_tool",
    "arguments": {
      "name": "fetch",
      "arguments": {
        "url": "https://example.com"
      }
    }
  }
}
```

标准手动 `mcpServers` 配置片段：

```json
{
  "mcpServers": {
    "beast-search": {
      "command": "/usr/local/bin/bs",
      "args": ["mcp", "--mode", "discover"]
    }
  }
}
```

### `config.toml` 开关

当 `--mode custom` 未传入 `--tools` 时，`bs mcp` 会从 `config.toml` 加载 `enabled_tools`。它还会为 `local` 工具读取 `allow_local_roots`。

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
allow_local_roots = []
```

### 缓存、限流与安全规则

- **PageCache (`bs-mcp`)：** 按 `(url, format, outline, prune, no_links, max_chars)` 作为键的内存 LRU 缓存。最多保留 `16` 个页面（`KEPT_PAGES`），总计最大 `4 MiB`（`MAX_CACHE_BYTES`），TTL 为 `5 分钟`（`PAGE_TTL = 300s`）。
- **抓取分块：** 每次 `fetch` 分块最多返回 `40,000` 字符（`PAGE_CHARACTERS`），传入 `offset` 即可分页。
- **并发限制：** 最多 `4` 个并发工具调用（`WORK_CONCURRENCY`）。
- **HTTP 传输限制 (`--http`)：** `POST /mcp` 将请求体限制为 `1 MiB`（`MAX_BODY`），对每个客户端 IP 实施每 `60` 秒 `120` 次请求的滑动窗口限流，校验 `Origin` 与 `Host` 头以防 DNS 重绑定，并在非回环接口强制要求 Bearer 鉴权（除非显式传入 `--no-auth`）。
- **提示词注入边界：** 传入 `--wrap-untrusted` 可对返回给模型的外部内容加上边界定界符。
- **自愈错误示例：** 传入无效 CDP URL 会在启动服务器前直接报错并给出明确校验提示；在 `discover` 模式下调用未知工具时会提示先检查 `search_tools`。

### 诚实的免密钥边界

- 核心工具 `search`、`fetch`、`docs`、`research`、`pkg`、`dataset`、`jobs`、`books`、`ui`、`fonts`、`colors`、`apis` 与 `free` 均无需 API 密钥或外部无头浏览器。
- 受门控的社交源（如 X、LinkedIn、Instagram、TikTok 或限流的 Reddit 端点）会返回显式警告，而不会静默返回空结果。
- `--cdp-url` 为可选参数，仅在你主动提供时才会连接已运行的浏览器。

### 常见问题

**我应该从哪种 MCP 模式开始？**
如果只需要网页搜索与抓取且追求极低上下文开销，请选择 `lean`；如果希望仅通过两个路由工具（`search_tools` 与 `call_tool`）就能调用全部领域工具，请选择 `discover`。

**`--http` 需要鉴权吗？**
回环绑定（`127.0.0.1`）可直接供本地客户端使用。非回环绑定请设置 `--auth-token`（或 `BEAST_MCP_AUTH_TOKEN`）；未鉴权的远程绑定会被拒绝，除非你显式传入 `--no-auth`。

**如何进一步降低工具定义的 Token 占用？**
将 `--mode discover` 与 `--compact-schemas` 组合使用：后者会保留 `name`、`inputSchema.type`、`required`、`enum` 与嵌套属性类型，同时去除冗长的说明文字与注解。

## `v0.2.0` 已验证 Schema 层级与自愈机制

| MCP 模式 | 工具数 | RPC 字符数 | Tools JSON | 估算 Token | 相比 `full` 节省 |
| --- | --- | --- | --- | --- | --- |
| **`discover`** | `2` (`search_tools`, `call_tool`) | **`1,022`** | `941` | `~235` | **`-96.3%`** |
| **`lean`** | `2` (`search`, `fetch`) | **`1,033`** | `989` | `~247` | —（低于 `1,100` 字符上限） |
| **`full --compact-schemas`** | **`39`** | **`12,952`** | `12,871` | `~3,218` | **`-49.7%`** |
| **`full`** | **`39`** | **`25,680`** | `25,599` | `~6,400` | 基准 |

- **溢出文件截断保护：** 超大工具输出会在原位压缩，并将完整内容写入本地溢出文件（`MAX_SPILL_FILE_BYTES = 8 MiB`、`MAX_SPILL_FILES = 32`、`MAX_SPILL_TOTAL_BYTES = 32 MiB`），同时附带 `[Truncated — Full output saved: <path>]` 提示。
- **自愈 `ErrorEnvelope`：** 工具出错时输出结构化诊断（`blocked_captcha`、`rate_limited`、`upstream_timeout`、`not_found`、`network_error`、`invalid_query`），包含 `did_you_mean`、`retry_example` 与 `hint` 字段，便于 Agent 在一轮内自我修正。
- **非阻塞引导提示：** 当 `first_run_seen == false` 且未设置 `remind_after_sessions` 时，`mcp` 会提供简洁的 4 选项提示（默认免密钥 Lean、自定义模式/功能、可选社交 BYOK 说明、稍后提醒），不会阻塞 `stdio`，也不会在对话中索要密钥或 OTP。

[文档索引](README.md)
