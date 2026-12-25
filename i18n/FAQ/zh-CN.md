# Beast Search (`bs`) 常见问题解答

面向开发者、团队与 AI Agent 的 Beast Search (`bs`) `v0.4.0` 直达参考。

返回 [README.md](../README/zh-CN.md) · [文档索引](../../docs/README.md) · [功能概览](../../FEATURES.md) · [基准测试](../../BENCHMARKS.md) · [安装指南](../../INSTALLATION.md)

---

## 1. 安装与运行时

### 如何通过 `npx`、`npm`、`cargo` 或 Docker 安装 Beast Search (`bs`)？

运行 `npx @priaansh-gupta/beast-search`（Node.js 18+）即可立即启动并打开交互式 `bs install` 向导。也可以通过 `npm install -g @priaansh-gupta/beast-search` 全局安装，使用 `cargo install bs-cli`（Rust 1.98+）从源码构建，从 GitHub Releases 下载静态压缩包，或运行 `ghcr.io/priaansh-gupta/beast-search:latest`。详见 [INSTALLATION.md](../../INSTALLATION.md)。

### `bs` 运行时是否需要 Python、Node.js、Deno、Docker 或 Chromium？

不需要。编译后的 `bs` 是完全独立的二进制文件，无需 Python、Node.js、Deno、Docker 或无头 Chromium。它使用 BoringSSL TLS 指纹模拟与隔离的离线 QuickJS-NG 沙箱，而不是启动庞大的浏览器集群。

### `bs` 发布版二进制体积多大？热启动有多快？

裁剪后的 Fat-LTO `bs.exe`（`v0.4.0`）发布版二进制为 `27.774 MiB`（`29,123,072` 字节），热启动中位数为 `93.57 ms`（`bs --version`，5 次热启动范围 `86.45`–`130.43 ms`）。

### `bs install` 会自动配置哪些 AI 编程 IDE 和 MCP 客户端？

`bs install` 会自动检测并配置已安装的客户端，包括 Google Antigravity、Claude Code、Claude Desktop、OpenAI Codex CLI、Cursor、OpenCode、VS Code Copilot、Gemini CLI、Windsurf、Cline 与 Zed。它仅列出本机检测到的客户端。

### 如何用 `bs install --dry-run` 预览 IDE 配置变更？

运行 `bs install --dry-run`（或 `bs install-mcp --dry-run`）可打印即将添加或更新的确切 MCP 配置条目，而不写入任何文件。确认无误后再运行 `bs install` 应用变更。

### 如何在不影响其他 MCP 服务器的情况下卸载 `bs`？

运行 `bs uninstall`（别名 `bs uninstall-mcp`）。它会精准移除各客户端配置中的 `beast-search` 条目，同时保留所有其他 MCP 服务器与注释。

### 如何运行 `bs mcp` 的极简只读 GHCR 容器？

运行 `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp`。如需跨全部 43 个工具的渐进式发现，请追加 `--mode discover`。

### 如何通过 `bs update --check` 检查和安装更新？

运行 `bs update --check` 可查看最新 GitHub Release 标签与校验和，不会修改本地二进制。运行 `bs update` 可下载并替换为经校验的发布构建。

---

## 2. 零密钥承诺与可选 BYOK

### 哪些 Beast Search 命令完全免费且零 API 密钥？

核心网页元搜索、隐身抓取、提取、爬取、站点地图、4 阶段深度研究、`Shopping & Coupons`（`bs shop`、`bs deals`）、技能安全扫描、`jobs`、`Identity Lookup`（`bs hunter`/`bs osint`）、开发者文档、包安全通告扫描、`Papers, Books & Patents`（合法 OA）、数据集、`Universities & Scholarships`、`Travel, Visas & Maps`、`Startups, Investors & Grants`、`Events, Vendors & Sponsors`、258 个新闻源、零密钥 `Media, Music & Sound`、`Fonts & Colors`、设计规范、`SEO`/`GEO`/`AEO`/`a11y` 审计及只读本地文件情报均零 API 密钥可用。

### 何时需要可选的 BYOK 令牌？核心搜索需要吗？

可选的自带密钥（BYOK）令牌永远不是核心搜索或抓取的必需品。仅当你需要在限制严格的社交平台（X、LinkedIn、Instagram、TikTok、Reddit OAuth）获取更深层的认证覆盖，或接入可选商业媒体源（Unsplash、Pexels、Pixabay、Freesound、Tenor、Giphy、Sketchfab）时才需要。

### 如何安全传递可选的社交与媒体密钥，避免粘贴到聊天中？

通过宿主原生的掩码字段（`mcpb/manifest.json` 的 `user_config`、`.claude-plugin/plugin.json` 的 `userConfig`、`.cursor-plugin/plugin.json` 的 `variables`）或本地环境变量配置可选密钥（`required: false`）。切勿将 API 密钥、Cookie 或 OTP 粘贴到 LLM 对话中。

### 如果 MCP 配置中可选的 `${VAR}` 模板令牌未设置会怎样？

未设置或未展开的 `${...}` 模板字符串会被视为缺失并被安全忽略。Beast Search 会自动回退至匿名/零密钥模式，而不会发送无效请求头或在启动时崩溃。

### `bs` 会在调试日志中脱敏密钥和 Cookie 吗？

会的。所有令牌、API 密钥与 Cookie 值在 `Debug` 实现与结构化诊断日志中均会被脱敏为 `[REDACTED]`。

### `bs` 会读取、修改或自动化我的个人浏览器配置文件吗？

不会。Beast Search 从不读取浏览器 Cookie 存储、不修改用户配置，也不驱动个人桌面浏览器。会话 Cookie 仅在显式传入 `--cookie-file` 或环境变量时启用。

### 自定义 `sources/` 覆盖层与 OPML 2.0 导入如何扩展零密钥订阅源？

Beast Search 支持 **14 个故障安全的 `sources/` 覆盖层**，无需重新编译即可添加自定义注册表、RSS 源、招聘板与投资者/社区目录；`bs news` 还支持 **OPML 2.0** 导入。无效条目只会安全告警，不会破坏内置源。详见 [docs/sources.md](../../docs/sources.md)。

---

## 3. MCP 模式、上下文预算与 `ErrorEnvelope`

### `lean`、`discover`、`full` 与 `custom` MCP 模式有何区别？

- `--mode lean` *(默认)*：暴露 `search` 与 `fetch`，上下文开销极低。
- `--mode discover`：暴露 `search_tools` 与 `call_tool`，作为覆盖全部 **45** 个工具的动态元路由器。
- `--mode full`：直接暴露全部 **45** 个工具（可加 `--compact-schemas` 精简说明）。
- `--mode custom --tools <list>`：仅暴露逗号分隔的白名单工具（或读取 `config.toml` 中的 `enabled_tools`）。

### `discover` 模式相比 `full` 使用多少工具和字符？

`discover` 仅暴露 `2` 个工具，占用 `1,022` 个 RPC 字符（`941` tools JSON，`~235` token）——相比 `full`（`43` 工具，`25,680` RPC 字符，`25,599` tools JSON，`~6,400` token）减少 **`-96.3%`**。`lean` 使用 `2` 个工具、`1,033` RPC 字符（`989` tools JSON，`~247` token），低于 `1,100` 字符上限。

### `discover` 模式如何在第 0 轮防止 MCP 工具膨胀？

`discover` 不会在每次对话提示中注入 43 个冗长的 JSON schema，而是只声明 `search_tools` 和 `call_tool`。Agent 按需搜索相关工具、仅拉取所需 schema 并立即调用，从而保持第 0 轮上下文精简。

### 何时应该使用 `bs mcp --mode full --compact-schemas`？

当客户端不方便调用元路由器、但希望以一半 token 成本直接看到全部 43 个工具时使用。它占用 `12,952` RPC 字符（`12,871` tools JSON，`~3,218` token），较完整冗长 schema 减少 **`-49.7%`**。

### 如何用 `--mode custom` 仅启用指定的 MCP 工具？

在 CLI 中传入 `--mode custom --tools search,fetch,docs,pkg,research`，或在 `config.toml` 中设置 `mcp_mode = "custom"` 与 `enabled_tools = [...]`，实现最小权限控制。

### 如何通过 Streamable HTTP 运行 `bs mcp` 并启用 Bearer 认证与 `Host`/`Origin` 防护？

运行 `BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080`。`/mcp` 端点强制执行 `1 MiB` 请求体限制、按 IP 滑动窗口限流（每 `60` 秒 `120` 次）、防 DNS 重绑定 `Host`/`Origin` 检查，并在非回环绑定上要求 Bearer 认证。

### 当 MCP 响应超出上下文限制时会怎样？

超大工具输出会在原地压缩并写入本地溢出文件（`MAX_SPILL_FILE_BYTES = 8 MiB`、`MAX_SPILL_FILES = 32`、`MAX_SPILL_TOTAL_BYTES = 32 MiB`）。响应会附带截断提示（`[Truncated — Full output saved: <path>]`），确保不会静默丢失数据。

### 什么是 `ErrorEnvelope`？Agent 如何从 `isError: true` 自愈？

当工具调用失败时，`bs mcp` 返回 `isError: true` 以及格式化为自愈 `ErrorEnvelope` 的 `structuredContent`。Agent 不会收到晦涩堆栈，而是获得机器可读的诊断码（`blocked_captcha`、`rate_limited`、`upstream_timeout`、`not_found`、`network_error`、`invalid_query`），从而在单次重试中恢复。

### 哪些 `ErrorEnvelope` 字段用于指导自动重试？

每个 `ErrorEnvelope` 都包含 `code`、`message`、`retryable`、`did_you_mean`、`retry_example` 与 `hint`。Agent 可检查 `retryable`、替换 `did_you_mean`，或直接运行 `retry_example`，无需猜测语法。

### `--text-only`、`--max-chars`、`--budget-tokens` 与 `--wrap-untrusted` 如何节省 token？

这些全局标志适用于每条 CLI 命令与 MCP 调用：`--text-only` 去除格式开销，`--max-chars <N>` 与 `--budget-tokens <N>` 执行 UTF-8 与代码块围栏安全的截断，`--wrap-untrusted` 为外部文本添加边界标签以中和提示注入。

---

## 4. 网页搜索与反爬抓取

### `bs search` 聚合了哪些搜索引擎？如何用 RRF (`k=60`) 排序？

`bs search` 并发扇出至 DuckDuckGo（含 Lite 回退）、Bing、Yahoo、Startpage、Mojeek 与 Wikipedia，以及可选的 `BS_SEARXNG_URL`。结果经过去重、追踪参数清理、严格 `site:` 过滤，并通过倒数排名融合（RRF，`k=60`）合并。

### `bs bench --search` 的实时搜索准确率如何？

在已验证的 `v0.4.0` `bs bench --search` 实测中，Beast Search 通过了 **`29 / 30` (`96.67%`)** 条查询，中位延迟 `0.7565 s`，p95 `1.3159 s`，RSS `20.57 MiB`。唯一未命中项为 `arch linux wiki`（预期 `archlinux.org`；当时部分引擎处于冷却期，且 `bing`/`wikipedia`/`yahoo` 返回瞬时错误）。

### 能否通过 `BS_SEARXNG_URL` 接入自托管 SearXNG 实例？

可以。设置 `BS_SEARXNG_URL=http://127.0.0.1:8888`（或你的实例 URL）即可将 SearXNG 纳入元搜索融合。留空则无需任何 Docker 配置。

### `bs fetch` 如何在不使用无头 Chromium 的情况下处理 TLS/HTTP2 指纹？

`bs fetch` 使用 BoringSSL TLS/HTTP2 客户端画像（`--preset`），直接从 Rust 发出符合现代浏览器的 TLS 握手、加密套件与 ALPN/请求头顺序，避免 Chromium 每个标签页数百 MiB 的内存开销。

### `bs bench --bots` 覆盖了哪些反爬厂商？实测通过率是多少？

已验证的 `v0.4.0` 运行通过了 **`44 / 61` (`72.13%`)** 个站点，中位延迟 `1.4579 s`，p95 `5.1848 s`，RSS `41.42 MiB`。明细：Akamai `8/8`、PerimeterX `6/6`、AWS WAF `3/3`、Anubis `3/3`、In-house `7/8`、Kasada `2/3`、Cloudflare `10/16`、DataDome `5/11`、Imperva `0/2`、Fastly `0/1`。

### `bs fetch` 如何离线解决 Anubis PoW 或轻量 JS 挑战？

`bs-challenge` 内置纯 Rust SHA-256 工作量证明求解器（`pow_challenge.rs`）用于 Anubis 风格挑战，并集成嵌入式离线 QuickJS-NG 运行时处理轻量插页式 JS 挑战。无需外部浏览器或网络回调。

### 离线 QuickJS-NG 沙箱的安全限制是什么？

不可信的挑战 JS 在隔离的离线 QuickJS-NG 沙箱中执行，限制为 `16 MiB` 堆内存、`256 KiB` 栈与 `5 s` 中断超时，零文件系统、网络与宿主进程访问权限。

### `bs fetch --preset` 如何提取干净的 Markdown、文本或 `@eN` 引用？

`bs fetch` 协商 Markdown 响应，运行高速纯 Rust HTML 解析器（`bs_5000` 基准：平均 `1.1084 ms`，比 Python `37.70 ms` 快 `34.0×`），支持 CSS 选择器裁剪，并可输出 `@eN` 元素引用供后续 Agent 操作。

### `bs crawl`（`redb` 溢出）和 `bs map`（`/llms.txt`、站点地图）如何避免失控爬取？

`bs crawl` 使用 `redb` 磁盘溢出、`AutoThrottle` 与 RFC 9309 `robots.txt` 合规来约束前沿队列，在大站爬取时保持内存平稳。`bs map` 通过 `/llms.txt`、`/robots.txt` 与 XML 站点地图发现 URL，避免盲目递归。

### `bs` 如何强制执行 SSRF 防护、DNS 绑定与重定向校验？

每次出站请求都会拒绝非 HTTP(S) 协议、内嵌凭据、`localhost`、私有/回环/链路本地/CGNAT/ULA IPv4 与 IPv6、NAT64 和 6to4 地址。套接字绑定已验证 IP 以防止 DNS 重绑定，且每一跳重定向都会重新校验（`MAX_REDIRECTS = 5`）。Webhook 校验复用 `bs_core::ssrf::is_public_ip`。

---

## 5. 深度研究与 4 阶段路由器

### `bs research` 如何在不调用 LLM API 的情况下完成 4 阶段深度研究？

`bs research` 运行确定性的纯 Rust 4 阶段路由器：（1）意图分类与查询规划，（2）并发多源搜索与抓取，（3）去重、排序与 2 跳链接扩展，（4）带内联 `[1]..[N]` 引用的证据综合。无需付费 LLM 密钥。

### 什么是 `ResearchIntent` 与 `FreshnessWindow`（`24h..5y` 时效衰减）？

`ResearchIntent` 对查询进行分类（如新闻、技术、对比、常青）以自动调整排序。`FreshnessWindow` 在 `24h` 到 `5y` 之间应用时间衰减曲线，使突发新闻偏向最新信源，基础主题保留权威参考。

### `score_with_confidence` 如何结合 RRF、交叉印证与域名权威度？

评分融合了倒数排名融合（`k=60`）、跨源交叉印证加分（多独立域名确认同一说法）、BM25F + `q-log` 词法相关性以及域名权威先验，得出透明的置信度分数。

### 当证据稀少或冲突时，`FallbackMeta` 会报告什么？

当主信源命中稀少、触发限流或出现冲突陈述时，`FallbackMeta` 会明确记录执行了哪些回退及置信度下降位置，为 Agent 提供诚实的来源溯源。

### 2 跳扩展如何生成内联 `[1]..[N]` 引用？

获取阶段 1–2 种子结果后，`bs research` 会跟踪高信号出站链接（2 跳扩展），核验支撑段落，并输出直接映射到源 URL 的编号引用（`[1]..[N]`）。

### `bs research` 如何处理冲突信源与重复 URL？

近似重复页面通过 MinHash 去重合并，多样性通过最大边际相关性（MMR）重排保留，冲突的定量或事实声明会并列呈现以便核验。

### 如何用 `--depth` 和 `--budget-tokens` 限制研究输出大小？

使用 `--depth <N>` 限制扩展/跳数，使用 `--budget-tokens <N>` 将综合简报压缩至适合 Agent 上下文窗口的大小。

### 何时使用 `bs search-batch` 或 `bs batch` DAG，而不是 `bs research`？

需要多个独立查询的原始并行搜索结果时使用 `bs search-batch`；需要编排最多 `32` 个依赖 DAG 步骤（支持 `$prev.<id>` 输出串联与 `select` 投影）时使用 `bs batch`。

---

## 6. 可选本地 AI Sidecar（`Vision, OCR & Embeddings`）

### `bs` 二进制中是否内置了任何 Vision、OCR、Embeddings 或 STT 模型？

没有。`bs` 二进制包含**零内置模型权重**，也不强制依赖任何 AI sidecar。核心二进制保持紧凑（`27.774 MiB`）且纯 Rust 运行。

### 可选的 `local_ai` sidecar 钩子如何默认保持关闭？

在 `config.toml` 与 `schema/beast-v1.json` 中，`local_ai.tier` 默认为 `off`。除非你显式启用，否则不会探测或启动任何外部 sidecar 进程、模型路径或推理后端。

### 如何在 SDK 或配置中设置 `extract_model_path` 或 `vision_model_path`？

如果你自带兼容的本地 sidecar，可在 `local_ai` 配置或 SDK 构建器中设置 `extract_model_path`（用于 `compact_extract`）或 `vision_model_path`（用于 `vision_model`）。路径仅限本地，绝不外传。

### 什么是 `ocr_mobile` 回退标志？何时激活？

`ocr_mobile` 是可选的 OCR 回退标志，当纯 Rust 文本提取对扫描版 PDF 或纯图页面返回空内容时启用。默认关闭，仅在显式开启且存在外部 sidecar 时激活。

### 可选的纯 CPU `compact_stt` 钩子支持哪 7 种语言？

当缺少 timedtext 字幕时，可选的纯 CPU `compact_stt` sidecar 钩子支持 7 种欧洲语言：`en`、`es`、`fr`、`de`、`it`、`pt` 与 `nl`。默认关闭且不内置权重。

### 可选本地 AI sidecar 是否需要在核心 Rust 二进制中引入 C FFI 绑定？

不需要。全部 14 个工作区 crate 均强制 `#![forbid(unsafe_code)]`，零 `unsafe {` 块，零 C FFI 绑定。任何可选 sidecar 均完全运行在安全 Rust 核心二进制之外。

### 不安装任何 AI sidecar 时，`bs` 是否保持 100% 功能完整？

是的。搜索、抓取、Markdown 提取、4 阶段研究、购物/优惠、YouTube `--list-tracks` 字幕、本地文件情报、审计以及全部 43 个 MCP 工具均依靠纯 Rust 实现完整运行。

---

## 7. 技能安全与供应链锁定

### `bs skill-search` 在不执行代码的情况下静态检测哪些威胁？

`bs skill-search`（别名 `bs skill`）执行 100% 静态零执行检查，涵盖提示注入（`PI-001..003`）、Unicode 走私（`UNI-001..004`）、密钥外泄（`EXFIL-001..003`）、危险 Shell/eval 执行（`EXEC-001..005`）、MCP 工具投毒（`MCP-001..004`）、仿冒抢注与 SPDX 许可证问题（`SUP-001..003`）。

### `bs skill-search` 如何发现 MCP 工具投毒与隐藏提示注入？

它会检查 `SKILL.md`、脚本载荷、隐藏 HTML 注释与 `mcp.json` 工具描述中的指令覆盖短语、数据外泄指令及 schema 不匹配项，并给出精确的 `file:line` 证据。

### `bs skill-search` 是否检测 Unicode 走私（零宽、双向控制、同形字）？

是的。规则 `UNI-001..004` 会标记不可见零宽字符、双向（bidi）覆盖控制符以及混合脚本同形字。

### `0..=100` 风险评分与 `Safe`/`Caution`/`DoNotInstall` 结论如何计算？

每次扫描将加权规则严重度汇总为确定性的 `0..=100` 风险分，并给出 `Safe`、`Caution` 或 `DoNotInstall` 结论及精确的规则 ID 与 `file:line` 位置。

### 如何用 `--pin` 和 `--verify-pin` 防范 Agent 技能“地毯拉取”篡改？

运行 `bs skill-search <target> --pin skill.pin.json` 记录 `SKILL.md`、脚本文件与 MCP `tools/list` schema JSON 的确定性 SHA-256 快照。后续更新或运行前执行 `--verify-pin skill.pin.json` 即可发现增删改文件与 schema 漂移。

### 哪些压缩包限制可防止 zip 炸弹与路径穿越？

Zip 压缩包检查将读取上限设为 `16 MiB`，并在内存检查前拒绝路径穿越（`../`）、绝对路径、Windows 盘符与空字节条目。

### `bs skill-search` 能否扫描本地目录、`.zip`、`mcp.json` 与 GitHub 仓库？

可以。直接向 `bs skill-search <target>` 传入关键词、`owner/repo`、URL、本地目录、`.zip` 或 `mcp.json` 即可。

### `bs skill-search` 是否检查仿冒抢注与 SPDX 许可证问题？

是的。规则 `SUP-001..003` 检查包/技能名称的仿冒相似度，并核验声明的 SPDX 许可证元数据是否缺失或不兼容。详见 [docs/skill-search.md](../../docs/skill-search.md)。

---

## 8. 招聘与职业情报

### `bs jobs` 如何零密钥查询 10 个 ATS API 下的 533 家雇主？

`bs jobs` 并发访问 533 家雇主在 10 个 ATS 平台（含 Greenhouse、Lever、Ashby 与 Workable 风格接口）上的公开未认证 JSON 端点，无需 API 密钥。

### `bs jobs` 包含哪些实时远程招聘源与区域招聘板？

除 ATS 端点外，`bs jobs` 聚合了 8 个实时远程招聘订阅源与 109 个区域/全球招聘板，无需抓取登录墙。

### `bs jobs` 中的零 Cookie LinkedIn Guest Jobs 搜索如何工作？

`bs jobs` 匿名访问 LinkedIn 公开的 Guest Jobs 搜索端点（零 Cookie、零账号凭据），返回结构化职位名称、公司、地点与直达投递链接。

### `bs jobs` 能否根据简历匹配岗位或追踪运行间变化？

可以。传入本地简历文件即可评估岗位相关度，对比已保存快照即可发现新增或下架职位。

### `bs jobs` 如何计算岗位真实性评分？

每个职位会结合 ATS 来源、雇主官方域名匹配度、重复/重发信号与新鲜度启发式指标生成真实性评分，帮助过滤过期或幽灵岗位。

### 能否按远程、职位或国家过滤 `bs jobs`？

可以。使用职位关键词以及远程和地区/国家筛选条件即可精准缩小结果范围。

### 如何通过 `sources/` 覆盖层添加自定义招聘板？

在 `sources/` 目录放置自定义 JSON/TOML 覆盖条目即可注册额外的 ATS slug 或区域招聘板，无需重新编译。详见 [docs/jobs.md](../../docs/jobs.md) 与 [docs/sources.md](../../docs/sources.md)。

---

## 9. `Identity Lookup`（`bs hunter` / `bs osint`）与域名侦察

### `bs hunter`（`bs osint`）与 Sherlock、Maigret、Findomain 相比如何？

`bs hunter`（别名 `bs osint`）将用户名枚举、被动子域名发现、技术栈指纹识别、RDAP 查询与 IOC 检查整合进单个零密钥 Rust 二进制文件，无需 Python 虚拟环境或多个独立工具。

### 内置了多少用户名特征与 Wappalyzer 兼容技术指纹？

`bs hunter` 内置 **480 条用户名特征**用于跨平台账号发现，以及 **60 条 Wappalyzer 兼容技术指纹**用于识别框架、CDN、分析工具与服务端技术栈。

### `bs hunter` 使用哪些被动证书透明度（CT）数据源？

它查询公开的被动证书透明度（CT）日志以枚举子域名，不向目标基础设施发送侵入性主动扫描流量。

### `bs hunter` 如何通过软 404 过滤与 favicon 哈希降低误报？

`bs hunter` 不再仅凭 HTTP 200 判断，而是用正文签名对照软 404 模式，并计算 favicon 哈希以核验身份、减少误报。

### `bs hunter` 是否支持 IANA RDAP 查询与域名关联评分？

支持。它查询官方 IANA RDAP 端点获取注册信息、域名服务器与生命周期日期，并计算发现基础设施间的域名关联评分。

### `bs hunter` 中的 TweetFeed v1 IOC 模式是什么？

IOC 模式从 TweetFeed v1 拉取公开威胁情报指标（IP、域名、URL、哈希），零 API 密钥支持防御性分诊与情报富化。

### `bs hunter` 是否为被动/只读且受 SSRF 保护？

是的。所有查询均为被动/只读并经过共享 SSRF 防护，屏蔽私有、回环、链路本地与云元数据 IP 段。

### 如何在 CI 或 SOC 流水线中以 JSON 模式运行 `bs hunter`？

在任意 `bs hunter <target>` 命令后添加 `--json` 即可输出结构化 JSON，便于 `jq`、SIEM 接入或 CI 检查。详见 [docs/hunter.md](../../docs/hunter.md)。

---

## 10. `Universities & Scholarships`、`Travel, Visas & Maps` 与 `Papers, Books & Patents`

### `bs academia` 提供哪些子命令？

提供五个专注的子命令：`uni`（高校发现与对比）、`scholarships`（截止日期与资助）、`tests`（入学考试与日期）、`exchanges`（国际交换项目）与 `visa`（10 个官方学生签证门户）。详见 [docs/academia.md](../../docs/academia.md)。

### 如何用 `bs academia uni` 对比高校或查看公/私立性质？

运行 `bs academia uni --compare` 查看并排对比，数据结合 Wikidata 公立/私立分类增强。

### `bs academia scholarships` 能否将截止日期导出为 `.ics` 日历文件？

可以，支持直接导出 `.ics` 导入 Google Calendar、Apple Calendar 或 Outlook。

### `bs academia visa` 包含多少个官方学生签证门户？

直连 **10 个官方政府学生签证门户**，包括实时 GOV.UK Content API JSON 查询。

### `bs visas --country <ISO2>` 如何覆盖 15 个官方政府门户与 8 种签证类型？

`bs visas --country <ISO2>` 将查询直接路由至 **15 个官方政府移民门户**（覆盖工作、学生、旅游、数字游民、过境等 **8 种签证类型**），避免跳转第三方导流网站。详见 [docs/visas.md](../../docs/visas.md)。

### 防伪造官方域名保护如何保障 `bs visas`？

每个返回的门户 URL 都会对照官方政府域名后缀白名单校验，防止仿冒或商业网站冒充官方移民指南。

### `bs papers` 是否支持合法开放获取的 `--extract` 与 `--download`？

是的。`bs papers` 搜索 arXiv、OpenAlex、Semantic Scholar 与 Europe PMC，仅对合法开放获取（OA）全文 PDF 与预印本支持 `--extract` 和 `--download`，绝不绕过出版商付费墙。

### `bs books` 基于哪些合法公版与 OA 图书馆？

聚合 Open Library、Internet Archive、DOAB、OpenStax/LibreTexts、Gutendex 与 Google Books（`free-ebooks` 过滤），支持合法 OA `--extract` 与 `--download`。详见 [docs/books.md](../../docs/books.md) 与 [docs/patents.md](../../docs/patents.md)。

### `bs maps --preset` 使用哪些地点搜索数据源？

使用 OpenStreetMap Nominatim 与 Overpass（零密钥），并支持可选 Google Maps URL 与 `--preset` 精简输出。详见 [docs/maps.md](../../docs/maps.md)。

---

## 11. `Startups, Investors & Grants` 与赞助商

### `bs startups --mode` 支持哪些模式？

支持 `launches`、`funding`、`funded`、`launch`、`sponsors` 与 `investors`，一条命令覆盖产品发布目录、融资公告、赞助商发现与投资者研究。详见 [docs/startups.md](../../docs/startups.md)。

### `bs investors` 如何零密钥查询 SEC EDGAR Form D/C 与 Form ADV 链接？

直接查询官方公开的 SEC EDGAR `Form D` / `Form C` 文件及 IARD/SEC AdviserInfo `Form ADV` 链接，无需 API 密钥。详见 [docs/investors.md](../../docs/investors.md)。

### `bs investors` 对 SEC EDGAR 请求遵循什么限速与 User-Agent 规则？

为遵守 SEC 公平访问规则，两次 EDGAR 请求间强制 `110 ms` 间隔并发送合规的识别性 `User-Agent` 头。

### `bs investors` 索引了哪些公开开放投资者目录？

除 SEC EDGAR 外，还搜索 OpenVC、Colaeb、FindFunding.vc、FishTank、NFX Signal 及 `investors` 覆盖层中的自定义条目。

### `bs sponsors` 如何通过 OpenCollective、GitHub Sponsors、JSON-LD 与 ProPublica 990 发现赞助商？

结合 OpenCollective GraphQL v2、GitHub Sponsors 公开 HTML、活动 JSON-LD 赞助商块、ProPublica Nonprofit Explorer v2（Form 990）与新闻/CFP 查询。详见 [docs/sponsors.md](../../docs/sponsors.md)。

### 创业额度与资助目录在哪里（`bs free`）？

`bs free` 搜索精选开发者免费额度、云创业抵扣金与资助列表，支持 `--stack` 推荐零成本技术栈与 `--compare` 生成对比表。详见 [docs/free.md](../../docs/free.md)。

### `bs shop` 如何处理商品查询、条码、汇率与出行比价链接？

`bs shop <query> --kind product|barcode|flights|trains` 查询 Open Food/Products/Beauty/Pet Food Facts、Open Prices、Wikidata `wdt:P3962` 及可选 `UPCITEMDB_KEY`，通过缓存的 Frankfurter 汇率（`24h` TTL）换算货币，生成确定性航班/火车深链接（`source_type: "comparison_link"`），并对受限商城诚实报告 `blocked_waf`/`captcha_required`。结构化商家页面使用 `bs-extract::commerce` 的纯 Rust 定点 `Money` 运算（零 `f64` 精度漂移），并将 `New` 置于 `Refurbished`/`Used`/`Unknown` 之前。详见 [docs/shop.md](../../docs/shop.md)。

### `bs deals` 如何发现优惠并屏蔽 SEO 优惠券农场？

`bs deals [query] --category general|tech|games|groceries|travel|student|tickets` 查询 CheapShark（保留要求的归因链接）、OzBargain 与 DealNews RSS、官方第一方优惠页及 Reddit 优惠版块。SEO 优惠券农场会被 `BLOCKED_COUPON_FARM_DOMAINS` 拦截，每条结果均携带 `VerifiedStatus` 来源标记及结账有效性免责声明。详见 [docs/deals.md](../../docs/deals.md)。

### `bs free` 与 `bs startups --mode launch` 使用哪些 `CC BY 4.0` 数据集？

`bs free` 集成 `curated startup credits catalog`（`CC BY 4.0`），`bs startups --mode launch` 集成 `curated launch directory catalog`（`CC BY 4.0`）。完整署名见 [NOTICE](../../NOTICE)。

### `bs free --stack` 如何推荐零成本起步技术栈？

从托管、数据库、认证、存储、邮件与监控领域挑选互补的免费额度服务商，帮助独立开发者零前期云支出启动项目。

---

## 12. 新闻、`Media, Music & Sound` 与 `Events & Communities`

### `bs news` 内置了多少经核验的 RSS/Atom 订阅源与国家？

内置 **258** 个经实时核验的 RSS/Atom 订阅源，覆盖 **32 个国家**及全球主题（`ai`、`business`、`crypto`、`finance`、`forex`、`health`、`markets`、`science`、`sports`、`technology`、`world`）、Hacker News、Lobsters、Product Hunt 与 Dev.to。

### `bs news` 是否包含 OPML 2.0 导入与 Forex Factory 财经日历？

是的。支持通过 **OPML 2.0** 导入自定义订阅源、拉取 Google News RSS 及查看 Forex Factory 宏观财经日历。详见 [docs/news.md](../../docs/news.md)。

### `bs media` 如何搜索零密钥图片、音频、视频、GIF、3D 与图标源？

搜索 Wikimedia Commons（`gif`/`3d`）、Openverse、NASA Image/Video/Audio Library、Internet Archive（`gif`）、Met Museum CC0、Art Institute of Chicago IIIF、Iconify（20 万+ SVG）与 Poly Haven CC0（`gif`/`3d`）。可选 BYOK 源默认排除。

### `bs music` 支持哪些功能？

搜索零密钥开放目录：MusicBrainz、Cover Art Archive、ListenBrainz、LRCLIB（歌词）、Radio Browser、Wikidata 与 Openverse Audio。Deezer 与 FMA 默认排除；`--source itunes` 需显式启用。详见 [docs/music.md](../../docs/music.md)。

### `bs music --kind sfx` 如何处理类似 BBC RemArc 非商用音频的许可警告？

查询开放音效目录（Openverse、BBC、Mixkit、Pixabay、以及有密钥时的 Freesound），并显式标注许可警告——例如标记 BBC RemArc 条目为非商用/受限，避免误用于商业发布。

### `bs communities` 在不绕过 Turnstile 的前提下发现哪些公开平台？

发现 `Reddit & Discord`、Threads、WhatsApp Channels、Facebook Groups、`X & Threads` 社区/列表、Lemmy、Matrix、Slack 与网络论坛。绝不绕过登录墙或 Turnstile/CAPTCHA 验证。详见 [docs/communities.md](../../docs/communities.md)。

### `bs doomscroll` 与 `bs intent` 如何衡量趋势、痛点与 `DemandSummary`？

`bs doomscroll` 聚合 Reddit、新闻、YouTube、GitHub 与 X 的热门信号；`bs intent` 提取高频痛点、替代方案讨论、教程需求并输出紧凑的 `DemandSummary`。

### `bs youtube --list-tracks` 如何在不下载视频的情况下获取多语言字幕？

瞬时列出所有可用的公开 timedtext/字幕轨道而无需下载视频文件。`bs youtube --transcript` 优先精确匹配手动语言轨，其次区域前缀、任意手动轨、最后首个可用轨。

### `bs reddit` 使用哪些零密钥数据源？何时需要 OAuth？

使用 PullPush、Arctic Shift 等公开 JSON/归档回退。由于 Reddit 对匿名流量限流严格，复杂查询或实时评论排序可能返回 `auth_required` 告警，除非配置可选 Reddit OAuth 凭据。

---

## 13. 社交平台与 BYOK 隐私

### 哪些社交命令无需登录即可公开查询？

`bs x`、`bs linkedin`、`bs insta`、`bs facebook` 与 `bs tiktok` 通过零密钥公开端点与域名校验搜索语法发现公开主页、帖子与视频。

### 为什么严格登录墙会在匿名模式下返回部分结果？

主流社交网络对主页、评论树与深度分页设置严格登录墙和反爬验证。Beast Search 会诚实返回部分公开数据并附带告警，而非静默返回空结果或绕过认证。

### 可选的 `--cookie-file` 与 `--cdp-url` 如何在不触碰个人配置的情况下工作？

如需认证访问，请显式传入你自行导出的 `--cookie-file <path>` 或指向你所控已运行浏览器的 `--cdp-url ws://...`。Beast Search 从不读取默认浏览器配置目录。

### 为什么 TikTok 在印度会被标记为 ISP 封锁？回退行为如何？

TikTok 在印度受到 ISP/监管层封锁，因此来自印度 IP 的直接匿名请求会失败或超时。`bs tiktok` 会诚实检测网络封锁、标记限制，并在可用时回退至经域名校验的公开搜索摘要。

### `bs x` 如何使用 FxTwitter 与联合嵌入回退？

当匿名访问 X 页面触发登录拦截时，`bs x` 会回退至公开 FxTwitter、联合嵌入端点及域名校验搜索结果，零 API 密钥获取推文文本与元数据。详见 [docs/x.md](../../docs/x.md)。

### 域名校验的 `site:` 搜索语法如何防止伪造社交结果？

执行搜索回退时严格校验规范域名（`x.com`、`linkedin.com`、`instagram.com`、`facebook.com`、`tiktok.com`），过滤山寨爬虫站与 SEO 垃圾内容。

### 宿主原生的掩码配置字段如何保护令牌？

MCP 包与插件通过原生掩码字段（`user_config`、`userConfig`、`variables`）声明可选 BYOK 密钥，交由 IDE 在提示历史与仓库文件之外安全存储。

---

## 14. `Git Intelligence`、文档、包、设计、`Fonts & Colors` 与审计

### `bs git --arch` 的 4 层 Personalized PageRank 图谱输出什么？

计算 4 层 Personalized PageRank 符号图（`alpha=0.85`，在导入/定义/引用边上执行 `25` 次幂迭代），精准裁剪进 `--budget-tokens`，帮助 AI Agent 快速掌握仓库核心枢纽与模块边界。

### `bs git --advise` 包含哪些 ADR、容量估算与 Mermaid 流程图内容？

生成纯 Rust 系统设计报告，涵盖存储/API/缓存/队列权衡、CAP/PACELC 定位、故障模式、QPS/存储/出站带宽容量估算，以及附带 Mermaid 流程图的 1 页架构决策记录（ADR）。详见 [docs/git.md](../../docs/git.md)。

### 除 GitHub 外，`bs git` 还支持哪些 Git 托管平台？

支持多平台仓库摄取（含 GitHub、GitLab、Codeberg/Gitea 及本地仓库），内置密钥脱敏、变更影响范围分析、骨架提取与 Wiki 生成。

### `bs docs --llms`、`--diff` 与 `--stackoverflow` 如何工作？

`bs docs --llms` 获取 `/llms-full.txt`（回退 `/llms.txt`）；`--diff <pkg>@<v1>..<v2>` 对比不同版本库文档；`--stackoverflow` 执行零密钥 Stack Exchange 搜索，并兼容 `docs.rs`、MDN、PyPI、npm、Go、RFC、离线 Markdown 与 OpenAPI。详见 [docs/docs.md](../../docs/docs.md)。

### `bs pkg --upgrade-plan` 检查哪些生态与安全通告？

覆盖 **12 个注册表** 与 **9 类清单/锁文件**，运行 OSV 漏洞通告、semver 变更分级（`--latest`、`--check-manifest`、`--upgrade-plan`）、变更日志 URL 推断、SPDX 许可证检查、仿冒抢注扫描、SBOM 输出与 GitHub Actions 校验。详见 [docs/pkg.md](../../docs/pkg.md)。

### `bs design --lint`、`--export dtcg|css|tailwind` 与 `--breakpoints` 有什么用？

从一个或多个 URL 提取并合并 `DESIGN.md` 规范，使用 `--lint` 校验，导出为 W3C DTCG JSON、CSS 变量或 Tailwind v4（`--export dtcg|css|tailwind`），查询 UX 模式（`--patterns`），并输出移动优先断点（`--breakpoints`）。详见 [docs/design.md](../../docs/design.md)。

### `bs ui` 收录了多少 UI 库、主题与 CRO 框架？

收录 **156 个 UI 库**（`782` 条目）、**50 套主题**与 **23 个 CRO 框架**，纯本地检索零网络请求。详见 [docs/ui.md](../../docs/ui.md)。

### `bs fonts --fontsource` 包含多少字体？`--scale` 与 `--hygiene` 如何工作？

除 **113 款精选**开源字体外，`bs fonts --fontsource` 查询 **`1,700+`** 款 Fontsource 字体（24 小时本地缓存）。`--scale` 生成模块化 `px`/`rem`/`clamp()` 字阶，`--hygiene` 检查字体搭配与可读性。详见 [docs/fonts.md](../../docs/fonts.md)。

### `bs colors --from-image` 如何安全提取 PNG 调色板？

使用纯 Rust PNG 解码与调色板提取，受 **`32 MiB` 解压保护**限制以防解压炸弹，无需 Python/Pillow。

### `bs colors --combos`（WCAG/APCA）与 `--shadcn` 如何生成无障碍主题？

`--combos` 计算 WCAG 2.1 与 APCA 对比度配色组合，`--shadcn` 输出开箱即用的 `shadcn/ui` CSS 主题变量；同时支持色彩转换、色觉缺陷模拟、配色和谐、混色、OKLCH 色阶与 20 套内置调色板。详见 [docs/colors.md](../../docs/colors.md)。

### `bs audit --keywords` 如何零付费 API 完成 4 信号关键词发现？

结合公开自动补全引擎（Google、Bing、DuckDuckGo、YouTube、Wikipedia）与 `a-z`/疑问修饰词、疑问意图分类、SERP 重叠聚类、Wikimedia REST 页面浏览量作为免费需求代理，以及 H1–H3 标题缺口报告。

### `bs audit --a11y` 与 125+ SEO/GEO/AEO 规则检查哪些静态 HTML 项？

`bs audit`（别名 `seo`）运行 125+ 条 SEO 规则、`redb` PageRank 链接评分、GEO `/llms.txt` 与 AI 爬虫检查、AEO JSON-LD 检查及 CRO 检查。`--a11y` 静态检测缺失 `<img alt>`、标题层级跳跃、未标记表单输入、缺失 `<html lang>` 与重复 ID。详见 [docs/audit.md](../../docs/audit.md)。

---

## 15. 本地文件情报与 AI 会话搜索

### `bs local`（`bs find`）是否严格只读且在 MCP 中默认拒绝？

是的。`bs local`（别名 `bs find` / `bs files`）**100% 只读**，无任何静默破坏性操作。在 MCP 与默认 `config.toml` 中，`features.local.enabled` 为 `false` 且 `allow_local_roots` 为空，除非显式批准目录，否则默认拒绝（fail-closed）。

### 如何安全配置 `config.toml` 中的 `allow_local_roots`？

运行 `bs config set allow_local_roots "/path/to/repo"` 与 `bs config set features.local.enabled true`，或在单次 CLI 调用中传入 `--allow-local-root <PATH>`（`--root` / `--path`）。建议仅授权具体项目目录而非整个主目录。

### `bs local` 会屏蔽哪些敏感路径（`.git`、`.ssh`、`.env*`、凭据）？

`SecurityPolicy` 无条件屏蔽 `.git`、`.ssh`、`.gnupg`、`.aws`、`.kube`、`.azure`、`.netrc`、`.npmrc`、`.pypirc`、`.htpasswd`、`.env*` 密钥、`credentials*`、`secrets.json`/`.yaml`/`.yml`、SSH 私钥（`id_rsa`、`id_ed25519`、`id_ecdsa`、`id_dsa`）、`authorized_keys`、`known_hosts` 以及 `.pem`/`.key`/`.p12`/`.pfx`/`.kdbx` 文件。

### `bs local --props` 检查哪些内容？

输出 ISO-8601 UTC 时间戳、文件标志、流式 SHA-256（上限 `64 MiB`）、`2 KiB` UTF-8 预览以及**魔数 MIME 伪装检测**（`check_extension_spoof`）。

### `bs local` 能否检查压缩包、查找重复文件或扫描所有磁盘？

可以，且全程只读：`--list-archive <PATH>` 零解压检查 `.zip`、`.tar` 与 `.tar.gz`（检测 `zip-slip`、绝对路径、盘符前缀与空字节），`--duplicates` 通过大小分桶加流式 SHA-256 查重，`--all-drives` 枚举已挂载磁盘。

### `bs local --scan` 执行什么检查？

执行纯 Rust 启发式/签名威胁扫描（类 YARA 规则）并附带 git 状态徽章。`--check-scanners` 检查本地是否安装杀毒扫描器。两项命令均绝不上传或执行被扫描文件。

### `bs local --sessions` 搜索哪 9 种 AI 编程工具？

搜索 Claude Code（`~/.claude/projects`）、Claude Desktop、OpenAI Codex（`~/.codex/sessions`）、Cursor、Antigravity（`~/.gemini/antigravity/brain`）、Pi、Prime Agent、Google AI Studio 与 Gemini CLI 的本地日志（上限 `20,000` 个文件、深度 `12`、单文件 `8 MiB`）。详见 [docs/local.md](../../docs/local.md)。

---

## 16. 许可证、SDK 与故障排查

### Beast Search 使用什么许可证？如何申请商业双重许可？

Beast Search `v0.4.0` 采用 **GNU Affero General Public License v3.0 only (`AGPL-3.0-only`)**（[LICENSE](../../LICENSE)）。无法采用 `AGPL-3.0-only` 的组织可通过仓库维护者申请**商业双重许可**（详见 [CLA.md](../../CLA.md)）。

### `NOTICE` 和 `CLA.md` 中记录了哪些第三方 `CC BY 4.0` 署名？

[NOTICE](../../NOTICE) 记录了 `curated startup credits catalog`（用于 `bs free`）与 `curated launch directory catalog`（用于 `bs startups --mode launch`）的 `CC BY 4.0` 署名。[CLA.md](../../CLA.md) 涵盖贡献者版权/专利授权与商业双重许可条款。

### `bs` 提供哪些 SDK？

Beast Search 提供四个 SDK：
- **Rust：** `crates/bs-sdk`（以及全部 13 个独立工作区 crate）
- **Python：** `sdk/python/`（`beast-search`）
- **TypeScript：** `sdk/ts/`（`@priaansh-gupta/beast-search-sdk`）
- **Go：** `sdk/go/`

### 全部 14 个 Rust crate 是否都启用了 `#![forbid(unsafe_code)]` 且零 `unsafe` 块？

是的。全部 **14** 个工作区 crate（`bs-challenge`、`bs-cli`、`bs-core`、`bs-crawl`、`bs-dev`、`bs-extract`、`bs-jobs`、`bs-local`、`bs-mcp`、`bs-osint`、`bs-research`、`bs-sdk`、`bs-search`、`bs-social`）均强制 `#![forbid(unsafe_code)]`，`0` 个 `unsafe {` 块，46 个测试套件共 `918` 通过 / `0` 失败 / `0` 忽略，`cargo-audit` 报告 `0` 个 CVE。

### 为什么 `bs search` 有时会在部分引擎上显示 `cooldown (CAPTCHA)` 或 `HTTP 429`？

搜索引擎会临时对同一 IP 的频繁自动请求限流。Beast Search 会自动记录每个引擎的冷却时间，并路由至其余健康源，确保搜索持续返回结果。

### 如何排查 Reddit 或可选媒体源的 `auth_required` 告警？

`auth_required` 表示上游端点拒绝匿名访问（常见于 Reddit 限流或 Unsplash/Pexels/Pixabay/Freesound 等可选媒体源）。可改用默认零密钥源（`Openverse`、`Wikimedia`、`NASA`、`Met CC0`、`Iconify`、`Poly Haven`）或通过环境变量/掩码 IDE 字段提供可选 BYOK 令牌。

### 为什么部分反爬站点（Imperva、Fastly、严格 Cloudflare/DataDome）在 `bs fetch` 中仍会失败？

部分站点采用激进的 JS 指纹、TLS/HTTP3 挑战或交互式 CAPTCHA，Beast Search 有意拒绝破解或绕过此类验证。在 `v0.4.0` 中，`bs fetch` 通过 `44/61`（`72.13%`）反爬站点（Imperva `0/2`、Fastly `0/1`、Cloudflare `10/16`、DataDome `5/11`）。对于你拥有或获授权访问的站点，请传入 `--cdp-url` 连接自有浏览器或使用官方 API。

### 如何运行 `bs bench --smoke` 或 `bs config show` 诊断环境问题？

运行 `bs config show` 查看当前生效的 `config.toml` 开关、MCP 模式与 `allow_local_roots`。运行 `bs bench --smoke`（或 `bs --version`）在不压测外部站点的前提下验证启动健康度。

### 如何让 CI/构建在离线或自定义代理/超时环境下正常工作？

在离线 CI 中使用 `--json` 与确定性本地命令（`bs local`、针对本地 HTML 的 `bs audit`、针对本地目录/zip 的 `bs skill-search`、`bs pkg --check-manifest`、`bs git --arch`），并通过标准 `HTTP_PROXY`/`HTTPS_PROXY` 环境变量或 `config.toml` 超时设置适配代理。Windows 上请确保 `%USERPROFILE%\.cargo\bin` 或 npm 全局 bin 目录已加入 `PATH`。

---

## 17. 同类对比（客观开源概览）

*聚焦运行时、API 密钥要求、二进制体积与许可证的中立事实对比。*

### Beast Search 与 Firecrawl 相比如何？

Firecrawl 提供按信用计费的云端 API 与基于 Docker 的自托管栈。Beast Search 在单个 `27.774 MiB` Rust 二进制（`AGPL-3.0-only`）中提供本地 URL 转 Markdown、有界爬取与 `/llms.txt` 映射，零 API 密钥、零 Docker、零按页计费。

### Beast Search 与 Tavily 相比如何？

Tavily 是面向 AI Agent 的托管搜索 API，需密钥认证并按量计费。Beast Search 在本地通过 CLI 或 MCP 运行并发零密钥元搜索（RRF `k=60`）与 4 阶段带引用研究路由器。

### Beast Search 与 Exa 相比如何？

Exa 通过托管密钥提供面向 LLM 的神经/语义搜索 API。Beast Search 专注零密钥本地网页搜索、文档、合法 OA 论文及超精简 MCP 路由（`discover` 模式：`2` 工具，`1,022` RPC 字符，较 `full` 减少 `-96.3%`）。

### Beast Search 与 Perplexity Deep Research 相比如何？

Perplexity Deep Research 依赖托管 LLM 与云端检索综合多源报告。Beast Search 提供零 LLM 的 4 阶段纯 Rust 研究路由器（`ResearchIntent`、`FreshnessWindow`、交叉印证评分、`FallbackMeta`、内联 `[1]..[N]` 引用），本地运行无 LLM API 账单。

### Beast Search 与 Crawl4AI 或 Playwright 相比如何？

Crawl4AI 与 Playwright 依赖 Python/Node 运行时与无头 Chromium 实例（每个浏览器上下文常占数百 MiB 内存）。Beast Search 使用 BoringSSL TLS 指纹模拟与离线 QuickJS-NG 沙箱（`16 MiB` 堆 / `5 s` 超时），在 61 站反爬基准中仅占 `41.42 MiB` RSS。

### Beast Search 与自托管 SearXNG 相比如何？

SearXNG 是优秀的自托管元搜索引擎，通常通过 Docker 与 Python 部署。Beast Search 以单个静态二进制内置并发元搜索（无需 Docker），并支持通过 `BS_SEARXNG_URL` 接入现有 SearXNG 实例。

### Beast Search 与 Sherlock、Maigret、Findomain 相比如何？

Sherlock、Maigret 与 Findomain 是通常需单独安装运行的专用 Python/Rust OSINT 工具。`bs hunter` 将 `480` 条用户名特征、`60` 条 Wappalyzer 兼容指纹、被动 CT 子域名、IANA RDAP 与 TweetFeed IOC 富化集成在同一个 `bs` 二进制中。

### Beast Search 与 DataForSEO 或 Ahrefs 的关键词发现相比如何？

DataForSEO 与 Ahrefs 提供全面的商业反向链接库与付费关键词 API。Beast Search 不替代付费反链索引，而是通过 `bs audit --keywords` 从公开自动补全引擎、问题聚类、Wikimedia REST 浏览量与 H1–H3 标题缺口分析提供免费的 4 信号关键词发现。

### Beast Search 与 Snyk Agent Scan、SkillSpector 或 mcp-scanner 相比如何？

上述工具提供商业或生态专属的 Agent 安全扫描。`bs skill-search` 内置零执行静态检查（提示注入、Unicode 走私、MCP 工具投毒、数据外泄、仿冒抢注、SPDX）、`0..=100` 风险评分、`file:line` 证据与 SHA-256 防篡改 `--pin` / `--verify-pin` 验证。
