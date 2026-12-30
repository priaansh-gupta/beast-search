<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs)：零密钥 Rust 网页搜索、隐身抓取、深度研究、购物与优惠券、身份查询与单工具 MCP 服务器" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.5.1" /></a>
  <img src="https://img.shields.io/badge/rust-1.101%2B-c74d33.svg" alt="Rust 1.101+" />
  <img src="https://img.shields.io/badge/crates-14%20pure%20safe%20Rust-1D1B1A.svg" alt="14 个纯安全 Rust crate" />
  <img src="https://img.shields.io/badge/memory-~12%20MiB%20RSS-c7964d.svg" alt="~12 MiB RSS" />
  <img src="https://img.shields.io/badge/MCP-1%20tool%20%2F%2053%20actions-c7964d.svg" alt="单工具 MCP bs_run (53 actions)" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-68%20guides-839794.svg" alt="68 篇指南" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**不必再为网页搜索按次支付 API 费用，也无需启动数 GB 内存的无头 Chrome。**
**一个纯安全 Rust 二进制文件（`v0.5.1`，MSRV `1.101`），将 40 个零密钥搜索、研究、市场与情报工作流打包为 CLI、单工具 MCP 服务器（`bs_run`，`readOnlyHint: true`，`53` 个规范 action）以及 4 语言 SDK。**

无需 Python、Node.js、Deno、Docker 或 Chromium，零强制 API 密钥。安装时，`bs` 会配置其**定制打包的本地运行时**（`static-embed` 设备端语义索引，磁盘缓存 `~29 MiB` / 压缩包 `~3.7 MiB`，经过 SHA-256 完整性校验），使语义索引 **100% 在本地 CPU 上运行**，零云端调用并支持优雅离线回退。结构化提取（`compact-extract`）采用高速纯 Rust 确定性解析器（`JSON-LD`、hydration 数据块、HTML 表格、DOM 密度、PDF/标记提取器），无需下载神经提取模型。

```bash
npx @priaansh-gupta/beast-search
```

*立即运行并启动交互式 `bs install` 向导。查看[全部安装方式](#快速安装与连接-ai-agent)以了解 Homebrew、Scoop、Cargo、Python（`uvx`）与 Docker。*

**[快速安装](#快速安装与连接-ai-agent)** · **[功能概览](../../FEATURES.md)** · **[文档（68 篇指南）](../../docs/README.md)** · **[基准测试](../../BENCHMARKS.md)** · **[常见问题](../FAQ/zh-CN.md)** · **[SDK](#sdk-与安装包)** · **[安全与许可证](#安全隐私与许可证)**

---

## 功能矩阵

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search 40 项功能矩阵（左 20 项，右 20 项）" width="100%" />
</p>

| 核心 Web、AI、开发与设计 | 生态、发现与日常生活 |
| :--- | :--- |
| **网页搜索**：零 API 密钥跨多引擎获取干净、经过排序的结果 | **初创公司、投资者与资助**：追踪新品发布、融资动态、投资者申报文件与无股权资助 |
| **隐身抓取**：清爽读取受保护的现代网页，告别臃肿的浏览器内存占用 | **潜客发现**：挖掘符合道德规范的 B2B/B2C 公开企业与社区购买信号 |
| **智能提取**：将杂乱网页、PDF、文档与表格转换为清晰易读的 Markdown | **活动、供应商与赞助商**：查找场地、本地供应商、公开社区及往届活动赞助商 |
| **文档索引**：零嵌入章节树、样板评分与整洁表格提取 | **购物与优惠券**：全球商品比价、汇率换算价格查询及可靠优惠发现 |
| **站点爬取与地图**：数秒内梳理整站结构、站点地图与核心页面 | **法律与金融**：检索 7 个司法管辖区的官方法律法规、判例与公开申报文件 |
| **深度研究**：基于交叉核验信源与最新结果生成结构化、带引用的简报 | **消费者安全**：跨 26 个信源核查全球召回、药品标签、定价与食品评分 |
| **多步工作流**：串联 32 步 DAG 工作流，内置 10 个即用 `recipes/*.json` 预设 | **API、免费额度与替代品**：浏览精选公共 API，为任意项目搭建零成本起步技术栈 |
| **价格与页面监控**：本地追踪历史低价、补货状态切换及 JSONPath/CSS 页面差异 | **全球市场、贸易与加密**：只读宏观、贸易与市场指标（`markets` #53），附带强制免责声明 |
| **设备端智能**：`static-embed` CPU 语义索引（缓存 `~29 MiB`）+ 确定性结构化提取 | **招聘求职**：纯 Rust ATS 解析器、多招聘板规范、JSON-LD、零 LLM 分面与 `bs jobs --analyze` |
| **技能搜索**：发现 Agent 技能并在接入环境前进行风险扫描 | **网站与身份核查**：被动 `bs hunter --site`（响应头、TLS、DoH DNS、拦截列表）与足迹核查 |
| **实时文档**：拉取最新框架、库与语言文档，告别过时猜测 | **高校与奖学金**：对比全球高校、奖学金、入学考试与交换项目 |
| **开放数据集**：跨信源重排、HF 许可证与预览，外加启发式质量检查 | **论文、图书与专利**：arXiv、bioRxiv、medRxiv、Crossref、BibTeX/RIS 与来源账本 |
| **包安全与漏洞**：`bs vuln`/`cve`/`sec`（NVD 2.0、KEV、EPSS、OSV、GHSA、MITRE）+ SARIF 导出 | **新闻与趋势**：通过 `quick-xml`/`feed-rs`（`bs-social::news`）流式解析 RSS/Atom、日历与趋势 |
| **安全扫描器**：被动静态密钥规则、OWASP 链接、PR diff 门禁与分诊模式 | **媒体、音乐与音效**：查找免费图片、视频、图标、曲目、歌词、电台与音效 |
| **Git 智能**：`bs git --anatomy`、PageRank 图谱、ADR 建议与 `estimated_tokens_saved` 回执 | **Reddit 与 Discord**：挖掘真实讨论、用户痛点与活跃公开服务器 |
| **SEO、GEO 与 AEO**：定位排名缺口、AI 就绪问题、关键词与无障碍修复 | **X 与 Threads**：追踪微博客上的公开对话、动态与讨论 |
| **设计系统**：从在线网站捕获配色、间距与设计令牌，生成可用规范 | **YouTube、TikTok 与 IG**：Shorts/嵌入/直播 ID、`oEmbed`、字幕与可选 `--media-sidecar` |
| **UI 与主题**：从精选组件库、主题预设与转化模式中自由选择 | **旅行、签证与地图**：查询官方政府签证指南与丰富的本地地点信息 |
| **字体与配色**：探索开源字体、构建流体字阶并检查无障碍配色方案 | **文件搜索**：使用 `grep-searcher` 安全检查本地文件、重复项、元数据、威胁与 AI 对话 |
| **意图与痛点**：挖掘带情感评分的购买意图讨论、抱怨与产品对比 | **分析与监控**：`bs status --json`、`bs analytics`（`redb`）、`bs hook` 与每周信源金丝雀检测 |

---

## 基准测试与已验证的 `v0.5.0` 事实

最终 LLVM PGO `bs 0.5.0` 基准数据跟踪于 [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json) 与 [`BENCHMARKS.md`](../../BENCHMARKS.md)。

| 指标 | 已验证 `v0.5.0` 结果 | 详情 |
| :--- | :--- | :--- |
| **工作区与工具链** | **`14` 个纯安全 Rust crate** | MSRV **`1.101`**（Rust `1.101.0`，Edition `2024`，`trim-paths = "object"`） |
| **自动化测试** | **`6,414` Rust（+ `53` 文档）+ `75` Go/Py/TS = `6,489`** | `0` 失败，`0` 忽略 |
| **安全性与许可证** | **`0` 个 CVE · `cargo deny` 退出码 `0`** | `#![forbid(unsafe_code)]`，`96` 条已核验克隆账本条目 |
| **数据包（`ruzstd`）** | **`10` 个 Tier-A 包（`636,640 B`）** | 相对 `15 MiB` 上限的压缩占比（`4.05%`） |
| **MCP `bs_run`（200 次调用）** | **`0.18 ms` `p50` / `0.31 ms` `p95`** | `1` 个工具（`53` actions），`11.71 MiB` RSS，`0` 错误 |
| **冷启动与二进制（PGO `v0.5.0`）** | **`53.74 ms` 中位数（`--version`）** | `55.86 ms` `status --json`，`44.74 MiB`（`46,909,440` B），1k req 漂移 `0.10%` |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.5.0 基准测试对比" width="100%" />
  </picture>
</p>

<!-- sanitize:comparison-start -->
### 何时搭配 / 同类对比

面向常见开源与托管工作流的客观定位：

| 场景 | Beast Search (`bs`) | 替代方案 |
| :--- | :--- | :--- |
| **URL 转 Markdown 与爬取** | 单个本地 Rust 二进制，零按次计费，无需 Docker | 托管 API（如 Firecrawl）以云端托管队列换取本地执行 |
| **Agent 搜索与带引用研究** | 零密钥多引擎搜索与 4 阶段带引用研究简报 | API 优先搜索工具（如 Tavily、Exa、Perplexity）提供托管索引与 LLM 综合 |
| **受保护页面抓取** | 轻量 TLS 指纹模拟与沙箱 JS | 无头浏览器（如 Crawl4AI、Playwright）为重型客户端应用运行完整 Chromium |
| **自托管元搜索** | 单二进制内置多引擎，并支持可选自定义 SearXNG | 托管 SearXNG 通过 Docker 提供多用户 Web UI 与可插拔 Python 服务 |
| **身份查询** | 一条命令完成用户名、域名、技术栈、RDAP、CT 与 IOC 检查 | 专用工具（如 Sherlock、Maigret、Findomain）深耕单一侦察任务 |
| **SEO、GEO 与 AEO 审计** | 基于公开信号的关键词发现、页面审计与无障碍检查 | 商业套件（如 DataForSEO、Ahrefs）提供专有点击流与反向链接图谱 |
| **Agent 技能安全** | 安装前进行静态扫描与防篡改哈希锁定 | 企业扫描器（如 Snyk Agent Scan、SkillSpector）集成策略仪表盘 |
<!-- sanitize:comparison-end -->

---

## 快速安装与连接 AI Agent

### 1. 安装 CLI

**npm（Node.js ≥ 18）：**

```bash
npm install -g @priaansh-gupta/beast-search && bs install
```

**macOS / Linux（Homebrew）：**

```bash
brew install priaansh-gupta/search/beast-search
```

**Windows（Scoop）：**

```bash
scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search
```

**Rust 预编译二进制（Cargo Binstall）：**

```bash
cargo binstall bs-cli
```

**Python 启动器（零 Rust/Node）：**

```bash
uvx --from beast-search-cli bs --version
```

**Docker（只读容器）：**

```bash
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. 连接 AI 编程 IDE

运行 `bs install`（或 `bs install --dry-run`）自动配置已安装的客户端，不会影响其他 MCP 服务器。随时可通过 `bs uninstall` 移除。

<!-- sanitize:comparison-start -->
| IDE / Agent | 安装方式 |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` 然后 `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install`（交互式多选 TUI） |
<!-- sanitize:comparison-end -->

### 3. 运行单工具 MCP 服务器（`bs_run`）

```bash
bs mcp                                                                            # stdio: 1 tool (bs_run, 53 actions)
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"  # Streamable HTTP /mcp
```

每个错误都会返回结构化自愈信封（`code`、`message`、`retryable`、`did_you_mean`、`retry_example`、`hint`），方便人类与 AI Agent 在下一次尝试时自动恢复。

---

## 架构

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14-crate 纯安全 Rust 工作区架构" width="100%" />
</p>

---

## 功能目录与文档

每项能力都在 **[`docs/README.md`](../../docs/README.md)**（`68` 篇 Markdown 指南）中配有文档：

| 分类 | 指南数 | 核心工作流 |
| :--- | :---: | :--- |
| **核心 Web、研究与配置** | `12` | 网页搜索、隐身抓取、Markdown 提取、站点爬取与地图、批处理 DAG、工作流配方（`recipes/*.json`）、深度研究、自定义覆盖层、SDK |
| **开发、安全与设计** | `11` | 实时文档、Git 架构、包审计、技能安全、身份查询、SEO/GEO/AEO 审计、设计系统、UI、字体、配色、API 与免费额度 |
| **数据、市场、商业与发现** | `31` | 购物与优惠券、潜客发现（`prospects`）、法律检索（`legal`）、消费者安全（`safety`）、全球市场（`markets` #53）、招聘、初创公司、投资者、资助、赞助商、高校与奖学金、旅行与签证、论文、图书、专利、数据集、新闻、社区、音乐与音效、媒体、地图与社交平台 |
| **本地文件、MCP、运维与平台** | `14` | 只读文件情报、监控、AI 会话、单工具 `bs_run` MCP、统一技能（`1` + `7` 参考文档）、安装器、基准测试、自更新、Shell、[`auth`](../../docs/auth.md)、[`analytics`](../../docs/analytics.md)、[`hooks`](../../docs/hooks.md)、[`runtime`](../../docs/runtime.md)、[`monitoring`](../../docs/monitoring.md) |

---

## SDK 与安装包

| 生态 | 包名 | 适用场景 |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.5.1"`（[指南](../../docs/sdk.md)） | 原生强类型构建器、钩子、SSRF 安全 Webhook 或直接嵌入 crate |
| **Python** | [`beast-search`](../../sdk/python/)（`pip install beast-search`） | 强类型 AI 流水线与数据工作流 |
| **Python CLI** | [`beast-search-cli`](../../packaging/pypi-cli/)（`uvx --from beast-search-cli bs`） | SHA-256 校验的二进制启动器（无需 Rust/Node） |
| **TypeScript** | [`@priaansh-gupta/beast-search-sdk`](../../sdk/ts/)（`npm install @priaansh-gupta/beast-search-sdk`） | 零依赖 ESM SDK，适用于 Node.js 服务、Web 应用与 Agent 工具链 |
| **Go** | [`github.com/priaansh-gupta/beast-search/sdk/go`](https://pkg.go.dev/github.com/priaansh-gupta/beast-search/sdk/go@v0.5.1) | 封装本地 `bs` CLI 的轻量后端服务 |
| **npm CLI** | `@priaansh-gupta/beast-search` | 一键安装并自动执行 SHA-256 二进制校验（无需 Rust 工具链） |

---

## 安全、隐私与许可证

- **内存与依赖安全：** 全部 `14` 个工作区 crate 及 `bs-cli/src/main.rs` 均强制开启 `#![forbid(unsafe_code)]`（`0` 个 `unsafe {` 块）；`cargo audit` 报告 **`0` 个漏洞**，`cargo deny` 退出码 `0`（详见 [`SECURITY.md`](../../SECURITY.md)）。
- **默认失败关闭（Fail-Closed）：** 每个本地路径 MCP action 均默认 `allow_local_roots = []`，并对 `batch` 按工具启用污点拦截；`bs auth` 系统密钥环默认失败关闭（除非显式传递 `--accept-tos --allow-plaintext-auth-file`，否则返回 `KEYRING_UNAVAILABLE`）。
- **SSRF 与 DNS 绑定：** 拒绝非 HTTP(S) 协议、凭据、`localhost`、私有/回环/链路本地/CGNAT/ULA IPv4 与 IPv6、NAT64 及 6to4 地址；锁定已验证 IP 并逐跳复查重定向（`MAX_REDIRECTS = 5`）。
- **离线 QuickJS-NG 沙箱：** `16 MiB` 堆内存、`256 KiB` 栈、`5s` 中断超时；零文件系统、网络、进程或环境变量访问权限。
- **防伪造官方签证保护：** `bs visas` 将门户限制为经核验的官方政府域名，避免硬编码过时费用。
- **许可证：** 采用 **[`AGPL-3.0-only`](../../LICENSE)** 发布。无法采用 `AGPL-3.0-only` 的组织可申请**商业双重许可**（见 [`CLA.md`](../../CLA.md)）。

---

[贡献指南](../../CONTRIBUTING.md) · [行为准则](../../CODE_OF_CONDUCT.md) · [治理说明](../../GOVERNANCE.md) · [维护者](../../MAINTAINERS.md) · [安全策略](../../SECURITY.md) · [无障碍说明](../../ACCESSIBILITY.md) · [升级指南](../../UPGRADING.md) · [常见问题](../FAQ/zh-CN.md) · [更新日志](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLM 索引](../../llms.txt) · [完整 LLM 参考](../../llms-full.txt)
