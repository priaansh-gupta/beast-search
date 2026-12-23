<p align="center">
  <img src="../../assets/bs-banner.svg" alt="Beast Search (bs) — 零密钥 Rust 网页搜索、隐身抓取、深度研究、购物与优惠券、身份查询与 MCP 服务器" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml"><img src="https://github.com/priaansh-gupta/beast-search/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://github.com/priaansh-gupta/beast-search/releases"><img src="https://img.shields.io/github/v/release/priaansh-gupta/beast-search?label=release&color=c74d33" alt="Release v0.3.0" /></a>
  <img src="https://img.shields.io/badge/rust-1.98%2B-c74d33.svg" alt="Rust 1.98+" />
  <img src="https://img.shields.io/badge/binary-26.92%20MiB-1D1B1A.svg" alt="Binary 26.92 MiB" />
  <img src="https://img.shields.io/badge/unsafe-0%20blocks-c7964d.svg" alt="0 unsafe blocks" />
  <img src="https://img.shields.io/badge/MCP-43%20tools-c7964d.svg" alt="MCP 43 tools" />
  <a href="../../docs/README.md"><img src="https://img.shields.io/badge/docs-62%20guides-839794.svg" alt="62 篇指南" /></a>
  <a href="../../LICENSE"><img src="https://img.shields.io/badge/license-AGPL--3.0--only-839794.svg" alt="License: AGPL-3.0-only" /></a>
</p>

# Beast Search (`bs`)

**不必再为网页搜索按次支付 API 费用，也无需启动数 GB 内存的无头 Chrome。**
**单个 26.92 MiB 的 Rust 二进制文件即可提供 32+ 个零密钥搜索、研究、购物与情报工作流——开箱即用，可作为 AI Agent 插件、独立 CLI 和多语言 SDK 运行。**

无需 Python、Node.js、Deno、Docker 或 Chromium。

```bash
npx @priaansh-gupta/beast-search   # 立即运行并启动交互式 `bs install`
```

**[快速安装](#快速安装与连接-ai-agent)** · **[功能概览](../../FEATURES.md)** · **[文档（62 篇指南）](../../docs/README.md)** · **[基准测试](../../BENCHMARKS.md)** · **[常见问题](../faq/zh-CN.md)** · **[SDK](#sdk-与安装包)** · **[安全与许可证](#安全隐私与许可证)**

---

## 功能矩阵

<p align="center">
  <img src="../../assets/bs-features.svg" alt="Beast Search 32 项功能矩阵（左 16 项，右 16 项）" width="100%" />
</p>

| 核心 Web、AI、开发与设计 | 生态、发现与日常生活 |
| :--- | :--- |
| **网页搜索** — 零 API 密钥跨多引擎获取干净、经过排序的结果 | **初创公司、投资者与资助** — 追踪新品发布、融资动态、投资者申报文件与无股权资助 |
| **隐身抓取** — 清爽读取受保护的现代网页，告别臃肿的浏览器内存占用 | **活动、供应商与赞助商** — 查找场地、本地供应商、公开社区及往届活动赞助商 |
| **智能提取** — 将杂乱网页、PDF、文档与表格转换为清晰易读的 Markdown | **购物与优惠券** — 全球商品比价、汇率换算价格查询及可靠优惠发现 |
| **站点爬取与地图** — 数秒内梳理整站结构、站点地图与核心页面 | **API 与免费额度** — 浏览精选公共 API，为任意项目搭建零成本起步技术栈 |
| **深度研究** — 基于交叉核验信源与最新结果生成结构化、带引用的简报 | **可定制性** — 添加自定义订阅源、目录与偏好设置，不影响内置默认源 |
| **批处理工作流** — 串联数十个步骤，一次运行即可完成多阶段研究 | **招聘求职** — 搜索经核验的雇主、实时订阅源及区域招聘板，支持智能岗位匹配 |
| **视觉、OCR 与嵌入**\* — 可选本地扩展，识图读文并节省 AI token | **身份查询** — 一次遍历核查公开用户名、域名、技术栈与网络足迹 |
| **技能搜索** — 发现 Agent 技能并在接入环境前进行风险扫描 | **高校与奖学金** — 对比全球高校、奖学金、入学考试与交换项目 |
| **实时文档** — 拉取最新框架、库与语言文档，告别过时猜测 | **论文、图书与专利** — 搜索合法开放获取论文、公版图书与全球专利 |
| **开放数据集** — 查找适用于研究、分析与机器学习的干净公开数据集 | **新闻与趋势** — 跟踪全球与本地新闻、财经日历及热门社区话题 |
| **包与安全** — 审计依赖项、识别已知漏洞并规划安全升级 | **媒体、音乐与音效** — 查找免费图片、视频、图标、曲目、歌词、电台与音效 |
| **Git 智能** — 通过架构图谱与变更洞察快速理解陌生仓库 | **Reddit 与 Discord** — 挖掘真实讨论、用户痛点与活跃公开服务器 |
| **SEO、GEO 与 AEO** — 定位排名缺口、AI 就绪问题、关键词与无障碍修复 | **X 与 Threads** — 追踪微博客上的公开对话、动态与讨论 |
| **设计系统** — 从在线网站捕获配色、间距与设计令牌，生成可用规范 | **YouTube、IG 与 Facebook** — 搜索视频、字幕、逐字稿与公开创作者主页 |
| **UI 与主题** — 从精选组件库、主题预设与转化模式中自由选择 | **旅行、签证与地图** — 查询官方政府签证指南与丰富的本地地点信息 |
| **字体与配色** — 探索开源字体、构建流体字阶并检查无障碍配色方案 | **文件搜索** — 安全检查本地文件中的重复项、元数据、威胁与历史 AI 对话 |

*\*可选的 **视觉、OCR 与嵌入** 钩子默认关闭，不包含任何内置模型权重，未配置时会优雅降级。*

---

## 基准测试

以下所有数据均来自经验证的 **`v0.3.0`** 发布构建。完整 61 站点明细与可复现命令请见 [`BENCHMARKS.md`](../../BENCHMARKS.md)。

| 指标 | 已验证 `v0.3.0` 结果 | 详情 |
| :--- | :--- | :--- |
| **二进制体积** | **`26.916 MiB`** (`28,223,488` B) | 裁剪后的单个可执行文件 (`bs 0.2.0`) |
| **热启动** | **`61.28 ms`** 中位数 | 3 次热启动 (`59.64`–`90.36 ms`) |
| **实时搜索（30 条查询）** | **`29 / 30` (`96.67%`)** | 中位数 `0.7565 s`，p95 `1.3159 s`，RSS `20.57 MiB` |
| **反爬受保护抓取（61 站）** | **`44 / 61` (`72.13%`)** | 中位数 `1.4579 s`，p95 `5.1848 s`，RSS `41.42 MiB` |
| **HTML 解析 (`bs_5000`)** | **`1.0099 ms`** 平均 | 比 `37.70 ms` Python 基线快 **`37.3×`** |
| **MCP `discover`（2 工具）** | **`1,022` RPC 字符** | `~235` token（较完整目录 **`-96.5%`**） |
| **MCP `lean`（2 工具）** | **`1,033` RPC 字符** | `~247` token（默认轻量模式） |
| **MCP `full --compact-schemas` (43)** | **`13,598` tools JSON 字符** | `~3,400` token（较完整目录 `-49.6%`） |
| **MCP `full`（43 工具）** | **`26,993` tools JSON 字符** | `~6,748` token（基线） |
| **测试与安全性** | **`710` 通过 / `0` 失败 / `0` 忽略** | `0` 个 `unsafe` 块，`0` 个已知 CVE |

<p align="center">
  <picture>
    <source media="(max-width: 720px)" srcset="../../assets/bs-bench-stacked.svg" />
    <img src="../../assets/bs-bench.svg" alt="Beast Search v0.3.0 基准测试对比" width="100%" />
  </picture>
</p>

### 同类对比

面向常见开源与托管工作流的客观定位：

| 场景 | Beast Search (`bs`) | 替代方案 |
| :--- | :--- | :--- |
| **URL 转 Markdown 与爬取** | 单个本地 Rust 二进制，零按次计费，无需 Docker | 托管 API（如 Firecrawl）以云端托管队列换取本地执行 |
| **Agent 搜索与带引用研究** | 零密钥多引擎搜索与 4 阶段带引用研究简报 | API 优先搜索工具（如 Tavily、Exa、Perplexity）提供托管索引与 LLM 综合 |
| **受保护页面抓取** | 轻量 TLS 指纹模拟与沙箱 JS（峰值 RSS `41.42 MiB`） | 无头浏览器（如 Crawl4AI、Playwright）为重型客户端应用运行完整 Chromium |
| **自托管元搜索** | 单二进制内置多引擎，并支持可选自定义 SearXNG | 托管 SearXNG 通过 Docker 提供多用户 Web UI 与可插拔 Python 服务 |
| **身份查询** | 一条命令完成用户名、域名、技术栈、RDAP、CT 与 IOC 检查 | 专用工具（如 Sherlock、Maigret、Findomain）深耕单一侦察任务 |
| **SEO、GEO 与 AEO 审计** | 基于公开信号的关键词发现、页面审计与无障碍检查 | 商业套件（如 DataForSEO、Ahrefs）提供专有点击流与反向链接图谱 |
| **Agent 技能安全** | 安装前进行静态扫描与防篡改哈希锁定 | 企业扫描器（如 Snyk Agent Scan、SkillSpector）集成策略仪表盘 |

---

## 快速安装与连接 AI Agent

### 1. 安装 CLI

```bash
# 通过 npx 立即运行（Node.js >= 18）或全局安装
npm install -g @priaansh-gupta/beast-search
bs install

# 或从 crates.io 安装（Rust 1.98+）
cargo install bs-cli
bs install

# 或运行极简只读容器
docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp
```

### 2. 连接 AI 编程 IDE

运行 `bs install`（或 `bs install --dry-run`）自动配置已安装的客户端，不会影响其他 MCP 服务器。随时可通过 `bs uninstall` 移除。

| IDE / Agent | 安装方式 |
| :--- | :--- |
| **Google Antigravity** | `bs install --client antigravity` |
| **Claude Code** | `/plugin marketplace add priaansh-gupta/beast-search` 然后 `/plugin install beast-search@beast-search` |
| **Claude Desktop** | `bs install --client claude-desktop` |
| **OpenAI Codex CLI** | `bs install --client codex` |
| **Cursor** | `bs install --client cursor` |
| **OpenCode / VS Code / Gemini CLI** | `bs install --client opencode` / `vscode` / `gemini` |
| **Windsurf, Cline, Zed** | `bs install`（交互式多选 TUI） |

### 3. 选择 MCP 模式

```bash
bs mcp --mode lean                         # 默认：search + fetch（2 个工具）
bs mcp --mode discover                     # 覆盖全部 43 个工具的元路由器（2 个工具，-96.5% 字符）
bs mcp --mode full --compact-schemas       # 压缩版全部 43 个工具（-49.6% 字符）
bs mcp --mode full                         # 完整 43 工具目录
bs mcp --mode custom --tools search,fetch,research,git
bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"
```

每个错误都会返回结构化自愈信封（`code`、`message`、`retryable`、`did_you_mean`、`retry_example`、`hint`），方便人类与 AI Agent 在下一次尝试时自动恢复。

---

## 架构

<p align="center">
  <img src="../../assets/bs-architecture.svg" alt="Beast Search 14-crate Rust 工作区架构" width="100%" />
</p>

---

## 功能目录与文档

每项能力都在 **[`docs/README.md`](../../docs/README.md)**（`62` 篇指南）中配有**产品概览**、**技术参考**、**Mermaid 架构图**及可复制粘贴的 CLI/MCP 示例：

| 分类 | 指南数 | 核心工作流 |
| :--- | :---: | :--- |
| **核心 Web、研究与配置** | `12` | 网页搜索、隐身抓取、Markdown 提取、站点爬取与地图、批处理 DAG、工作流配方（`recipes/*.json`）、深度研究、自定义覆盖层、SDK |
| **开发、安全与设计** | `11` | 实时文档、Git 架构、包审计、技能安全、身份查询、SEO/GEO/AEO 审计、设计系统、UI、字体、配色、API 与免费额度 |
| **数据、商业与发现** | `30` | 购物与优惠券、公开潜客（`prospects`）、法律检索（`legal`）、召回与食品安全（`safety`）、活动计算器（`events-calc`）、招聘、初创公司、投资者、资助、赞助商、高校与奖学金、旅行与签证、论文、图书、专利、数据集、新闻、社区、音乐与音效、媒体、地图与社交平台 |
| **本地文件、MCP 与运维** | `9` | 只读文件情报、价格与页面变动监控（`watch`）、AI 会话历史、MCP 服务器模式、Agent 技能、安装器、基准测试、自更新、交互式 Shell |

---

## SDK 与安装包

将 Beast Search 直接嵌入你的应用、Agent 或 CI 流水线——同一二进制文件、强类型客户端、零供应商锁定：

| 生态 | 包名 | 适用场景 |
| :--- | :--- | :--- |
| **Rust** | `bs-sdk = "0.3.0"`（[指南](../../docs/sdk.md)） | 原生强类型构建器、钩子、SSRF 安全 Webhook 或直接嵌入 crate |
| **Python** | [`sdk/python/`](../../sdk/python/) (`beast-search`) | AI 流水线、数据工作流与可选本地 Sidecar 配置 |
| **TypeScript** | [`sdk/ts/`](../../sdk/ts/) (`@priaansh-gupta/beast-search-sdk`) | Node.js 服务、Web 应用与 Agent 工具链（ESM & CJS） |
| **Go** | [`sdk/go/`](../../sdk/go/) | 封装本地 `bs` CLI 的轻量后端服务 |
| **npm CLI** | `@priaansh-gupta/beast-search` | 一键安装并自动执行 SHA-256 二进制校验（无需 Rust 工具链） |

---

## 安全、隐私与许可证

- **内存与依赖安全：** 全部 14 个工作区 crate 及 `bs-cli/src/main.rs` 均强制开启 `#![forbid(unsafe_code)]`（`0` 个 `unsafe {` 块）；`cargo-audit` 报告 **`0` 个 CVE**（传递依赖的 unmaintained 提示详见 [`SECURITY.md`](../../SECURITY.md)）。
- **SSRF 与 DNS 绑定：** 拒绝非 HTTP(S) 协议、凭据、`localhost`、私有/回环/链路本地/CGNAT/ULA IPv4 与 IPv6、NAT64 及 6to4 地址；锁定已验证 IP 并逐跳复查重定向（`MAX_REDIRECTS = 5`）。
- **离线 QuickJS-NG 沙箱：** `16 MiB` 堆内存、`256 KiB` 栈、`5s` 中断超时；零文件系统、网络、进程或环境变量访问权限。
- **防伪造官方签证保护：** `bs visas` 将门户限制为经核验的官方政府域名，避免硬编码过时费用。
- **只读 `bs local`：** 除非显式配置 `allow_local_roots`，否则在 MCP 中默认拒绝（fail-closed）；拦截 `.git`、`.ssh`、`.env*` 及凭据文件。
- **可选的仅限社交 BYOK：** 密钥在 `Debug` 日志中自动脱敏，未设置的 `${...}` 模板回退至匿名模式，绝不读取或自动化个人浏览器配置文件。
- **许可证：** 采用 **[`AGPL-3.0-only`](../../LICENSE)** 发布。无法采用 `AGPL-3.0-only` 的组织可申请**商业双重许可**（见 [`CLA.md`](../../CLA.md)）。第三方 `CC BY 4.0` 数据署名列于 [`NOTICE`](../../NOTICE)。

---

[贡献指南](../../CONTRIBUTING.md) · [行为准则](../../CODE_OF_CONDUCT.md) · [安全策略](../../SECURITY.md) · [无障碍说明](../../ACCESSIBILITY.md) · [常见问题](../faq/zh-CN.md) · [更新日志](../../CHANGELOG.md) · [CLA](../../CLA.md) · [LLM 索引](../../llms.txt) · [完整 LLM 参考](../../llms-full.txt)
