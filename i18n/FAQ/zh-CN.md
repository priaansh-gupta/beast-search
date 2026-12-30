# Beast Search (`bs`) v0.5.0：常见问题（FAQ）

本文档为 Beast Search（`bs`）v0.5.0 的完整 500 问参考手册（`14` 个纯安全 Rust crate、`53` 个只读 `bs_run` MCP action、MSRV `1.101`、`AGPL-3.0-only`）。

---

## 1. 核心特性与零密钥设计

### 用一段话概括，什么是 Beast Search（`bs`）？

Beast Search（`bs`）是一个纯安全 Rust 命令行工具、单工具 MCP 服务器（`bs_run`）以及 4 语言 SDK，覆盖网页搜索、隐身抓取、结构化提取、研究、全球市场、安全检查与本地文件情报。`v0.5.0` 版本基于 MSRV `1.101` 编译为单个独立二进制文件（`AGPL-3.0-only`），零强制 API 密钥，零 Node.js/Python/Docker 运行时依赖，也无需无头浏览器。

### 为什么 Beast Search 坚持零强制 API 密钥？

强制 API 密钥会给 AI 编程助手带来注册门槛、按次计费焦虑和密钥管理风险。通过直接调用公开端点、精选开放数据包、纯 Rust 解析器与多引擎搜索回退，`bs` 在安装后即可开箱即用。仅当针对受限平台执行可选的社交读取时，才可以通过 `bs auth` 手动配置小号会话。

### Beast Search 需要 Python、Node.js、Deno、Docker 或 Chromium 吗？

不需要。`bs` 二进制文件在 Windows、macOS 和 Linux 上原生运行，无需任何外部脚本运行时、容器引擎或浏览器安装。像 `npx @priaansh-gupta/beast-search` 或 `uvx --from beast-search-cli bs` 这样的语言启动器，只是负责下载并经 SHA-256 校验预编译的 Rust 二进制文件后再执行。

### Beast Search `v0.5.0` 工作区由多少个 crate 组成？

工作区由 **14** 个纯安全 Rust 库与二进制 crate 组成（`bs-core`、`bs-extract`、`bs-challenge`、`bs-search`、`bs-crawl`、`bs-mcp`、`bs-cli`、`bs-social`、`bs-dev`、`bs-local`、`bs-jobs`、`bs-research`、`bs-osint` 和 `bs-sdk`）。旧的孤立 crate `bs-news` 已合并至 `bs-social::news`，使新闻订阅、RSS/Atom 解析与社交信号共享同一套网络与安全层。

### `#![forbid(unsafe_code)]` 在整个工作区中意味着什么？

每个库 crate 的根文件以及 `bs-cli/src/main.rs` 都强制启用了 `#![forbid(unsafe_code)]`，同时 `Cargo.toml` 中设置了工作区 lint `unsafe_code = "forbid"`。这项由编译器强制执行的保证彻底杜绝了 Beast Search 自身源码中的裸指针解引用、手工内存别名错误与临时 FFI 块。

### `bs` `v0.5.0` 需要哪个 Rust 版本与 Edition？

Beast Search `v0.5.0` 使用 Rust Edition `2024`，并将 `rust-version = "1.101"` 设为最低支持版本（已在 `rustc 1.101.0` 上验证）。它充分采用了现代 Rust `1.101` 特性，例如发布构建中的 `trim-paths = "object"`、`#[optimize(size)]` 与 `#[optimize(speed)]` 提示、基于 `field_with` 的脱敏 `Debug` 格式化、`String::into_chars` 以及 `Vec::try_remove`。

### 发布配置中的 `trim-paths = "object"` 有什么作用？

在 `[profile.release]` 中设置 `trim-paths = "object"` 会指示 Cargo 与 `rustc` 从编译后的发布目标文件和 panic 消息中剥离本地绝对文件系统路径。这既提升了构建可复现性，也避免了在分发的 `bs` 二进制文件中泄露开发者用户名或工作区目录。

### Beast Search 是否引入了任何新的强制 C FFI 依赖？

没有。`v0.5.0` 的主要子系统全部由纯 Rust crate 承担：`ruzstd` 负责数据包解压，`chacha20poly1305` 与 `getrandom` 负责 AEAD 认证存储，`ed25519-dalek` 负责清单签名校验，`hmac` 与 `sha2` 负责哈希计算，`quick-xml` 负责流式 XML/OPML，`feed-rs` 负责订阅源，`grep-searcher`/`grep-regex` 负责本地搜索，`jaq-core` 负责 JSON 切片，`dom_smoothie` 负责正文可读性修剪，`serde-sarif` 负责 SARIF 报告。依赖图中仅保留了 `deny.toml` 中有明确记录的三条既有传递 `zstd-sys` 链路。

### `static-embed` 如何在不调用云端 API 的情况下工作？

安装时，`bs` 支持定制打包的本地语义索引资产（`static-embed`，磁盘缓存约 `29 MiB`，压缩包约 `3.7 MiB`，经 SHA-256 完整性校验）。它完全在本地 CPU 上运行，零外部嵌入请求；在离线或缺少缓存资产时，会优雅地回退到确定性评分。

### `compact-extract` 如何处理结构化提取？

`compact-extract` 运行高速纯 Rust 确定性解析器：包括 `JSON-LD`、hydration 数据块、HTML 表格、DOM 文本密度以及 PDF/标记提取器：无需下载任何神经提取模型。你可以获得可预测的延迟、可复现的输出和整洁的离线执行体验，而无需在磁盘上堆积数百 MB 的模型权重。

### 什么是 10 个 Tier-A `ruzstd` 数据包？

Tier-A 数据包是采用宽松许可证（`CC0-1.0`、`Unlicense` 或 `US-Gov-PD`）的参考数据集，使用纯 Rust `ruzstd` 压缩并与 `sources/pack_manifest.toml` 中的 SHA-256 指纹核验。它们压缩后总计仅 `636,640` 字节，远低于严格的 `15 MiB`（`15,728,640` 字节）总量上限，并且可在离线环境下伴随解压炸弹防护安全加载。

### Tier-B 运行时数据包与 Tier-A 数据包有何不同？

Tier-B 数据包存放体积较大或采用不同许可证的社区目录（如运行时 URL 清理规则、扩展 ATS 雇主代号或 OSINT 用户名规则列表），因此不应打包进核心二进制文件。相反，`bs sources sync` 会通过受 `PinnedResolver` SSRF 保护的 HTTPS 按需下载这些包，完成 SHA-256 校验，并在不可用时提供干净的 `--offline` 回退。

### Beast Search 中的覆盖层（overlays）与 BYO 自定义数据源是什么？

覆盖层是位于 `sources/` 目录下的声明式 TOML 配置文件（例如 `finance.toml`、`legal.toml`、`safety.toml`、`leads.toml`、`markets.toml`、`trade.toml`、`ats.toml`、`feeds.toml`、`threat_feeds.toml`、`privacy_grades.toml` 与 `startup-directories.toml`），用于描述精选公共接口与解析提示。你也可以接入自己的自定义数据源（BYO custom sources），可选的受限凭据会通过 `bs auth` 保存在 `source:<id>` 下，无需硬编码 URL 列表或泄露密钥。

### 为什么使用 `AGENTS.md` 而不是特定宿主的说明文件？

Beast Search 坚持工具无关的设计，以便在全部 12 种受支持的 MCP 宿主上保持一致的行为。将规范的 Agent 指南统一放在 `AGENTS.md` 与 `rules/beast-search.md` 中，可以避免为不同厂商 IDE 维护相互分叉的规则文件。

### `recipes/` 目录中内置了多少个工作流配方？

`recipes/` 中内置了 **10** 个即用型 JSON 工作流预设：`consumer-vet-company.json`、`event-planner.json`、`expat-city-brief.json`、`founder-launch-scan.json`、`last30days-pulse.json`、`paper-code-audit.json`、`parent-recall-check.json`、`security-advisory-brief.json`、`storm-brief.json` 与 `travel-brief.json`。每个预设都将真实的 `bs` 步骤串联成可复用的多步简报，你可以直接自定义或检查。

### `docs/` 目录中有多少篇指南？

仓库共提供 **68** 篇 Markdown 指南，索引自 [docs/README.md](../../docs/README.md)。内容涵盖核心网页搜索与抓取、开发/安全/设计工具、数据/市场/商业/发现工作流、本地文件搜索、单工具 `bs_run` MCP 用法、`auth`、`analytics`、`hooks`、`runtime`、`monitoring` 以及全部 4 种 SDK。

### 有多少自动化测试验证了 `v0.5.0`？

Beast Search `v0.5.0` 由 **5,099** 个 Rust 测试（另加 **53** 个文档测试）和 **71** 个 Go/Python/TypeScript SDK 测试共同验证，总计 **5,170** 个自动化测试，`0` 失败、`0` 忽略。测试覆盖单元测试、53 个 action 的 `bs_run` 契约矩阵、`assert_cmd` CLI 检查、`wiremock` HTTP 故障注入、`proptest` 属性测试以及 `insta` 快照测试。

### 验证 `bs` 安装在离线状态下正常工作的最快方式是什么？

依次运行 `bs --version` 与 `bs status --json`。这两条命令都在严格离线状态下执行，零网络请求，并以整洁的 JSON 返回编译版本、规范数据/缓存路径、当前运行时资产状态、数据包健康状况与 `redb` 存储状态。

### 设置 `BS_OFFLINE=1` 后 `bs` 会如何表现？

设置 `BS_OFFLINE=1` 会告知 Beast Search 及其运行时获取器跳过所有外部下载和远程更新检查。支持离线运行的 action：例如 `status`、`help`、`local`、`git`、`fonts`、`colors`、`apis`、`free`、`design` 检查以及缓存的 `PageCache` 读取：会继续正常工作，而依赖网络的命令则会返回明确、整洁的离线错误信封，不会挂起。

### `bs config` 控制哪些内容？

`bs config` 管理持久化的本地偏好设置，例如引导页忽略标记（`first_run_seen`）、会话提醒阈值（`remind_after_sessions`）以及默认策略。它将设置保存在由 `bs-core::paths` 解析的唯一规范操作系统配置目录中，确保 CLI、MCP 与安装器对状态位置达成一致。

### Beast Search 是完整无头浏览器的替代品吗？

不是。`bs` 擅长以远低于 Chromium 的内存占用完成高速 HTTP/TLS 指纹抓取、结构化提取、多引擎搜索和精选 API 查询。对于需要真实 DOM 点击、多步可视化登录或像素级截图渲染的重型交互式 SPA，请将 `bs` 与专用浏览器自动化工具配合使用。

### Beast Search 如何为脚本和 Agent 格式化结构化输出？

传入 `--json`（或 `--json=true`）即可在 `stdout` 上输出机器可读的 JSON，同时警告和诊断信息保留在 `stderr` 上。选项预解析会在 `--` 处停止，确保以连字符开头的字面查询词被当作用户输入而非 CLI 参数。

### 当用户输入了未知子命令或拼写错误时会发生什么？

Beast Search 会拦截 Clap 与运行时参数错误，并输出结构化 `ErrorEnvelope`，其中包含 `code`、`message`、`retryable`、`did_you_mean`、`retry_example` 与 `hint`。无论是人类用户还是 AI Agent，都可以立即自我修正，而无需从原始回溯中猜测参数语法。

### `bs` 会向维护者发送任何遥测数据吗？

不会。Beast Search 没有任何回传遥测、崩溃上报信标或后台分析上传。通过 `bs analytics` 请求的可选使用指标严格存储在本地 `redb` 中，并采用 CSPRNG 每日轮换盐值与 90 天保留 TTL。

### 为什么在 `README.md` 之外还维护 `FEATURES.md`、`BENCHMARKS.md` 和 `llms-full.txt`？

不同读者需要不同的入口：[README.md](../../README.md) 提供简洁概览与安装命令，[FEATURES.md](../../FEATURES.md) 用单行汇总所有工作流，[BENCHMARKS.md](../../BENCHMARKS.md) 记录来自 `benchmarks/v0.5.0.json` 的可复现测量结果，而 [llms-full.txt](../../llms-full.txt) 则打包适合 LLM 索引与文档搜索的整洁上下文。

### `v0.5.0` 中是否还保留了任何已弃用的旧版设备端 AI 命令或包装器？

早期版本中的孤立设备端辅助模块和旧版已弃用 SDK 包装器已在 `v0.5.0` 中移除。如果旧配置或脚本仍引用这些已移除的设置，`bs` 会发出清晰的弃用警告并忽略它们，不会导致启动失败。

### Beast Search 是否执行扫描图像文字识别或多模态图像推理？

不执行。Beast Search 不内置光学字符识别引擎或多模态图像理解模型。对于 PDF，`bs extract` 使用纯 Rust 文本与版面提取（可干净处理 `ToUnicode`/CMap 文本层），并在检测到扫描版 PDF 时主动提示，方便你将其交给专用工具处理。

### Beast Search 如何在支持 40+ 工作流的同时控制二进制体积？

发布配置启用了 `opt-level = 3`、`lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = "symbols"` 与 `trim-paths = "object"`。冷路径 CLI 帮助文本、静态目录构建器与 schema 格式化器还标注了 `#[optimize(size)]`，避免极少执行的数据膨胀热指令缓存。

### `bs` CLI 命令与 `bs_run` MCP action 有什么区别？

两者暴露的是同一批底层安全 Rust 领域 crate（`bs-search`、`bs-extract`、`bs-dev`、`bs-jobs`、`bs-osint`、`bs-social`、`bs-local`、`bs-research`、`bs-crawl`）。CLI 为人类和 Shell 脚本提供符合直觉的子命令、参数与终端格式化输出，而 `bs mcp` 则暴露单个 `bs_run` 工具，内含 **53** 个专为 LLM 工具调用 Token 预算优化的规范只读 action。

### Beast Search 能否完全运行在只读文件系统内？

可以。官方 Docker 调用使用 `--read-only --cap-drop ALL --memory 64m` 运行 stdio MCP 会话。只读 action 与 `bs status --json` 在磁盘上尚无数据库文件时，绝不会尝试创建 SQLite/`redb` 文件。

### `bs` 如何防范来自抓取网页的提示注入攻击？

启用 `wrap_untrusted`（Agent 的默认推荐值）后，抓取和搜索得到的外部文本会通过 `delimit_untrusted` 被包裹在显式的不可信内容边界标记内。这有助于下游 AI Agent 区分被动检索到的数据与受信任的系统或用户指令。

### `v0.5.0` 中的 `bs markets`（`#53`）有什么意义？

`markets` 是 `v0.5.0` 新增的第 53 个规范 action，提供跨数十个国家的只读全球宏观、央行、贸易、SEC 申报、加密/DeFi 与制裁名单查询。它在返回结构化公开数据的同时附带强制免责声明，提醒调用方输出结果不构成投资建议。

### 我可以将 Beast Search 的 crate 直接嵌入自己的 Rust 应用吗？

可以。工作区暴露了整洁的库 crate 与强类型 `bs-sdk` crate（`0.5.0`），提供构建器、钩子与 SSRF 安全 Webhook 辅助工具。由于工作区采用 `AGPL-3.0-only` 许可证，在分发衍生二进制文件或托管网络服务前，请先核实下游合规义务。

### 如何检查某项功能是否适合在自动化 CI 流水线中安全使用？

优先关注离线/只读参数（`--offline`、`--json`、`--quiet`、`--no-color`），并先执行 `bs status --json` 检查状态。所有 CLI 命令都会返回与 JSON 中 `exit_code` 字段一致的确定性退出码，`bs audit --format sarif` 则可输出适合 CI 安全仪表盘的标准 SARIF JSON。

### 在哪里可以找到 README、文档与 FAQ 的多语言翻译？

Beast Search 在 `i18n/` 目录下维护了 **19** 种语言的同步文档（`ar`、`bn`、`de`、`es`、`fr`、`hi`、`id`、`it`、`ja`、`ko`、`pl`、`pt-BR`、`ru`、`sw`、`ta`、`tr`、`ur`、`vi` 与 `zh-CN`）。每种语言目录都镜像了核心文档、`README.md` 与 500 问 `FAQ.md` 结构。

## 2. 安装、TUI、12 种宿主与钩子

### 在装有 Node.js 的机器上安装 Beast Search 最快的方式是什么？

在 Node.js 18 或更高版本上运行 `npx @priaansh-gupta/beast-search`（或 `npm install -g @priaansh-gupta/beast-search && bs install`）。npm 启动器会下载对应平台的发布归档，校验其 SHA-256 摘要，并启动交互式 `bs install` 向导，无需预先安装 Rust。

### 如何在 macOS 或 Linux 上使用 Homebrew 安装 Beast Search？

运行 `brew install priaansh-gupta/search/beast-search`。Homebrew 会将 `bs` 直接添加到 `PATH` 中，并跟踪 Formula 中声明的发布归档校验和，确保后续通过 `brew upgrade beast-search` 可重复升级。

### 如何在 Windows 上使用 Scoop 安装 Beast Search？

运行 `scoop bucket add search https://github.com/priaansh-gupta/search-scoop && scoop install beast-search`。Scoop 会将单个 `bs.exe` 可执行文件干净地管理在用户目录内，无需管理员权限或修改系统目录。

### 如何使用 Cargo Binstall 安装 Beast Search？

如果你已经安装了 Rust 工具链，请运行 `cargo binstall bs-cli` 获取目标平台的预编译发布二进制文件。这样可以避免从头编译整个 14-crate 工作区及 BoringSSL/TLS 依赖项。

### 如何使用 Python（`uvx` 或 `pip`）安装 Beast Search？

运行 `uvx --from beast-search-cli bs --version` 即可调用经校验的二进制启动器，无需安装 Node.js 或 Rust。当需要在代码中以编程方式封装本地 `bs` CLI 时，也可以单独安装强类型 Python SDK（`pip install beast-search`）。

### 如何通过 Docker 运行 Beast Search？

执行 `docker run --rm -i --read-only --cap-drop ALL --memory 64m ghcr.io/priaansh-gupta/beast-search:latest mcp` 即可启动加固的 stdio MCP 服务器。该容器丢弃所有 Linux 权限、强制只读根文件系统，并在 64 MiB 内存限制内轻松运行。

### 如何从源码构建 Beast Search？

安装 Rust `1.101.0` 或更高版本（以及用于既有传递 TLS 依赖项的 CMake、NASM 和平台 C 工具链），然后运行 `cargo build --release -p bs-cli --locked`。编译产物位于 `target/release/bs`（Windows 上为 `target\release\bs.exe`），默认开启 fat LTO 与 `trim-paths = "object"`。

### 预编译发布二进制文件在安装时是否经过 SHA-256 校验？

是的。npm 启动器（`@priaansh-gupta/beast-search`）、Python CLI 启动器（`beast-search-cli`）、Homebrew Formula、Scoop 清单、Winget 清单与 AUR `PKGBUILD` 均绑定了官方发布产物的 SHA-256 摘要。`bs update` 与 `bs sources sync` 的运行时下载同样会在替换文件前强制执行严格的 SHA-256 校验。

<!-- sanitize:comparison-start -->
### `bs install` 支持哪 12 种 AI 编程宿主和 IDE？

`bs install` 可检测并配置 **12** 种宿主：`antigravity`、`claude`、`claude-code`、`claude-desktop`、`cursor`、`codex`、`gemini`、`vscode`、`windsurf`、`cline`、`zed` 与 `opencode`。每种宿主只会写入其预期的配置格式，不会修改或删除其他并列的 MCP 服务器。
<!-- sanitize:comparison-end -->

### 如何在写入任何文件前预览 `bs install` 的修改内容？

运行 `bs install --dry-run`（可按需搭配 `--client <host>`）。试运行模式会打印每个目标配置路径和计划变更，而不会触碰你的文件系统，方便你在确认前审查编辑。

### 如何将 Beast Search 安装到 Google Antigravity？

运行 `bs install --client antigravity`。安装器会注册 `bs_run` MCP 服务器配置，并将统一技能与规则资产复制到预期的 Antigravity 插件目录布局中，使 `bs` 在所有会话中立即可用。

<!-- sanitize:comparison-start -->
### 如何将 Beast Search 安装到 `claude-code` CLI 宿主？

使用市场命令 `/plugin marketplace add priaansh-gupta/beast-search` 和 `/plugin install beast-search@beast-search`，或直接运行 `bs install --client claude-code`。`.claude-plugin/plugin.json` 清单会自动接入 `bs_run` MCP 服务器、统一技能、规则与失败开放（fail-open）钩子。

### 如何为 `claude-desktop` 宿主配置 Beast Search？

运行 `bs install --client claude-desktop`。它会通过原子写入安全更新 `claude-desktop` 的 JSON MCP 服务器配置，同时完整保留所有已有的其他服务器。
<!-- sanitize:comparison-end -->

### 如何将 Beast Search 连接到 Cursor？

运行 `bs install --client cursor`。这会安装 MCP 服务器条目以及 `.cursor-plugin/plugin.json` 与 `.cursor/rules/beast-search.mdc`，使 Cursor Agent 自动发现 `bs_run` 并遵循其 Token 预算默认值。

### 如何将 Beast Search 连接到 `codex` CLI 宿主？

运行 `bs install --client codex`。它会使用该 CLI 预期的配置格式注册 `.codex-plugin/plugin.json` 清单与 `bs_run` MCP 命令。

<!-- sanitize:comparison-start -->
### 如何将 Beast Search 连接到 `gemini` CLI 宿主？

运行 `bs install --client gemini`。它会配置 `gemini-extension.json` 并接入 `bs_run` stdio 服务器，使 `gemini` CLI 宿主能够调用全部 53 个规范只读 action。
<!-- sanitize:comparison-end -->

### 如何将 Beast Search 连接到 VS Code、OpenCode、Windsurf、Cline 或 Zed？

运行 `bs install --client vscode`（或 `opencode`、`windsurf`、`cline`、`zed`），或不带参数启动 `bs install` 在交互式 TUI 中一次勾选多个宿主。每个客户端适配器都会写入对应编辑器所要求的精确 stdio MCP 服务器模式。

### 禁用颜色时 Clack 风格交互式 TUI 会如何表现？

当设置了 `NO_COLOR` 或 `TERM=dumb` 时，Rusty TUI 会自动切换为不含 ANSI 转义码的纯 ASCII 提示。它也绝不会隐式放宽 `allow_local_roots`：除非你明确选择开启，否则本地文件系统访问始终保持失败关闭（fail-closed）。

### `bs install` 会覆盖我已有的 MCP 服务器吗？

不会。安装器会解析每个客户端的现有配置，仅合并 `beast-search` 条目，并完整保留并列 MCP 服务器定义、支持的注释以及其他无关环境变量。

### 如何从所有已配置的 IDE 中彻底卸载 Beast Search？

运行 `bs uninstall`。它仅撤销由 `bs install` 创建的条目，不会影响其他 MCP 服务器或无关的 IDE 设置。

### `bs install` 能否在 CI 或 dotfiles 脚本中非交互式运行？

可以。传入 `--client <name>`（或 `--dry-run` 等显式参数）可避免阻塞在交互式终端提示上，方便你在新开发机或 devcontainer 中自动完成配置。

### `skills/beast-search/` 下的统一技能布局是什么样的？

`v0.5.0` 不再将 31 个独立技能文件夹散落进 Agent 上下文窗口，而是提供 **1** 个统一技能（`skills/beast-search/SKILL.md`）搭配 `skills/beast-search/references/` 下的 **7** 篇按需加载参考指南：`academia-security.md`、`auth-safety.md`、`business-life.md`、`dev-design-audit.md`、`local-analytics.md`、`research-web.md` 与 `social-media-news.md`。这既将空闲 Token 开销降至最低，又在需要时保留了深度的领域指南。

### 为什么使用 7 篇懒加载参考文件而不是一个庞大的 `SKILL.md`？

在会话启动时加载所有领域参数与示例，会在每一轮对话中浪费数千个上下文 Token。将深入指南拆分为 7 篇聚焦文件，可以让 Agent 仅按当前用户请求读取相关的参考文档（例如 `research-web.md` 或 `dev-design-audit.md`）。

### `hooks/hooks.json` 和 `bs hook` 的用途是什么？

`hooks/hooks.json` 声明了轻量级生命周期钩子，直接调用 `bs hook` 而非脆弱的内联 `node -e` 脚本。它从 `stdin` 读取 JSON 并向 `stdout` 写入 JSON，在不拖慢 IDE 启动速度的前提下提供零 Node 依赖的会话启动提示。

### 如果 `bs hook` 失败、超时或找不到二进制文件会发生什么？

`bs hook` 采用失败开放（fail-open）设计：它会以退出码 `0` 返回并输出 `{}`，因此缺失二进制文件、受限环境或异常负载绝不会阻塞或破坏你的编程会话。它还会检测 `CI=1` 并在自动化流水线中保持安静。

### `bs hook` 在 Linux、macOS 和 Windows 上的速度有多快？

`bs hook` 经工程优化，在 Linux/macOS 上远低于 `50 ms`，在 Windows 上低于 `200 ms`。由于它直接以极小的 Rust 进程启动，零 Node.js 虚拟机开销，对 IDE 钩子几乎不增加可感知延迟。

### 当 Windows 上的二进制路径包含空格时，`bs hook` 能正常工作吗？

可以。Windows 钩子处理会正确引用路径，并利用 Rust `1.101` 的 `CommandExt::inherit_handles` 与 `ExitCodeExt` 改进，使位于 `C:\Program Files\` 或带空格用户文件夹中的路径也能稳定执行，避免 Shell 拆分错误。

### 为什么在 `v0.5.0` 中移除了旧的根目录 `hooks.json`？

早期版本维护了两个 JSON 结构互不兼容的冲突钩子文件。统一收敛到由 `bs hook` 驱动的 `hooks/hooks.json` 消除了跨插件的 schema 漂移，也去掉了对内联 JavaScript 单行脚本的依赖。

### 仓库根目录中的 `server.json` 是什么？

`server.json` 是描述 Beast Search `bs_run` 服务器、版本（`0.5.0`）、仓库 URL 与简洁描述（`<= 100` 字符）的 MCP Registry 元数据清单。自动化检查会确保其版本始终与 `Cargo.toml` 及各插件清单同步。

### `mcpb/manifest.json` 是什么？

`mcpb/manifest.json` 将 Beast Search 打包为暴露单一 `bs_run` 工具的 MCP Bundle（`.mcpb`）。支持 MCP Bundle 的桌面客户端可直接检查元数据、版本兼容性与启动参数，无需手动编辑 JSON。

### `bs install` 会自动启用 `local` 文件系统 action 吗？

不会。默认情况下，`allow_local_roots` 会被写入为空数组（`[]`），使每个本地路径 MCP action 保持失败关闭状态，直到你显式配置允许的目录。这可防止刚接入的 AI Agent 意外读取磁盘上的任意文件。

### 如何为 `bs` 的本地路径 MCP action 显式配置允许目录？

在你的 MCP 服务器参数或宿主配置中显式设置 `allow_local_roots`，填入你允许 Agent 检查的绝对目录路径（例如当前项目工作区）。即便在允许目录内部，敏感系统路径和凭据文件仍会被严格拦截。

### `bs update` 如何安全地升级二进制文件？

`bs update` 会检查最新发布清单，校验下载归档的 SHA-256 摘要（以及适用的分离签名），随后执行原子替换可执行文件。当启用 `BS_OFFLINE=1` 或 `--quiet` 时，它会安静地抑制交互输出或跳过网络检查。

### 安装后如何校验和同步 Tier-A/Tier-B 数据包？

运行 `bs sources verify` 即可在离线状态下核验本地数据包完整性、SHA-256 哈希与许可证元数据；运行 `bs sources sync` 可通过 HTTPS 获取更新的 Tier-B 运行时数据包。处于离线状态时，`bs sources sync --offline` 会保留现有已验证缓存，不会抛出致命错误。

### Beast Search 将数据、缓存和配置文件存储在哪里？

`bs-core::paths` 在 CLI、MCP 与安装器之间统一解析单个符合操作系统规范的基础目录：Windows 使用 `%LOCALAPPDATA%`/`%APPDATA%`，macOS 使用 `~/Library/Application Support` 与 `~/Library/Caches`，Linux 使用 `$XDG_DATA_HOME`/`$XDG_CACHE_HOME`/`$XDG_CONFIG_HOME`。合并四个旧版目录查找逻辑消除了缓存分裂和 `status --json` 输出不一致的问题。

### 我可以覆盖 Beast Search 在磁盘上的缓存或数据存储位置吗？

可以。`bs-core::paths` 遵循标准的 XDG/操作系统环境变量，允许你重定向缓存路径或隔离临时 CI 测试运行，避免污染主用户目录。

### 如何确认终端中的 `bs` 版本与 IDE 启动的 MCP 服务器版本一致？

在终端运行 `bs --version`，并与 `bs status --json` 或 IDE 的 MCP 检查器报告的 `version` 字段对比。如果 `PATH` 上存在多个副本（例如同时通过 Scoop 和 Cargo 安装），可使用 `which bs`（Linux/macOS）或 `Get-Command bs`（PowerShell）查看哪个二进制文件优先生效。

### 如果在 Windows 上编译出的新 Rust 二进制文件被杀毒软件标记怎么办？

Windows Defender 偶尔会对 `target/` 或 `.tmp/` 中刚生成的未签名二进制文件执行启发式扫描。为开发用的 `target/` 目录添加本地排除项可避免构建期间反复出现 I/O 卡顿；官方发布二进制文件始终附带可复现的 SHA-256 校验和以供核验。

### `bs install` 支持更新已安装的宿主配置吗？

支持。重新运行 `bs install --client <host>` 会以幂等方式将现有 `beast-search` 配置块更新为当前二进制路径与 `v0.5.0` 默认值，不会生成重复条目。

### `bs` 是否提供 Shell 自动补全脚本？

是的，CLI 提供标准的补全生成选项。Bash、Zsh、Fish 和 PowerShell 用户可以生成补全脚本，并在终端中通过 Tab 键补全子命令与参数。

### 为什么 `bs install` 不再接受 MCP `--mode` 或 `--tools` 参数？

在 `v0.5.0` 中，MCP 服务器始终暴露统一的单一 `bs_run` 工具，不再要求用户在多种容易混淆的工具暴露模式之间做选择。如需限制 Agent 可调用的 action，请在服务器环境中设置 `BS_POLICY_PROFILE`、`BS_ALLOW_ACTIONS` 或 `BS_DENY_ACTIONS`。

### 领域级的 `--mode` 参数（如 `extract --mode structured`）还支持吗？

支持。移除的仅仅是已废弃的 MCP 服务器暴露 `--mode` 参数。像 `bs extract --mode structured` 或 `bs prospects --mode ...` 这样的领域专属参数依然完整保留且行为不变。

### 如何以 Streamable HTTP 模式而非 stdio 模式运行 `bs mcp`？

运行 `bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"`。绑定到回环地址（`127.0.0.1`）并搭配显式 Bearer Token，可以防止在局域网接口上无鉴权地暴露本地搜索服务器。

### 多个 IDE 窗口可以同时通过 stdio 连接到 `bs mcp` 吗？

可以。每个 IDE 窗口通常会启动自己独立的轻量级 `bs mcp` stdio 进程（空闲 RSS 仅约 `11–12 MiB`）。`redb` 存储与 spool 机制能够安全处理跨进程并发访问，不会损坏分析或缓存状态。

### 如果在没有预编译二进制文件的平台上通过 `npm` 安装 `bs` 会发生什么？

npm 启动器会干净地识别不支持的 OS/架构三元组并打印清晰的错误提示。它会指引用户使用 `cargo install` 或以 Rust `1.101+` 从源码构建，并以非零退出码结束，不会静默安装损坏的占位文件。

### 安装 Beast Search 需要管理员或 `sudo` 权限吗？

不需要。npm 全局用户前缀、Homebrew（Apple Silicon）、Scoop、`cargo binstall`、`uvx` 以及 `bs install` 全部在用户可写目录内完成操作。

<!-- sanitize:comparison-start -->
### 如何检查 `claude-code` 或 Cursor 读取的精确 JSON 清单？

直接查看仓库根目录下的 `.claude-plugin/plugin.json`、`.cursor-plugin/plugin.json`、`.codex-plugin/plugin.json`、`gemini-extension.json` 或 `plugin.json`。所有清单的版本号均由 `the manifest sync check` 强制锁定为 `0.5.0`。
<!-- sanitize:comparison-end -->

### 为什么 `bs install` 在配置后会检查 `bs status --json` 或版本兼容性？

安装完成时立即确认二进制文件可正常执行非常重要。这可以在你切回编辑器前提前发现缺失的 `PATH` 条目、权限问题或可执行文件路径不匹配等故障。

### 我可以在一个 IDE 中保留 `bs_run`，同时从另一个 IDE 中卸载它吗？

可以。使用 `bs uninstall --client <host>` 仅移除指定客户端的注册信息，而不会影响同一台机器上已配置的其他 IDE。

### TUI 是否支持一次选择多个宿主？

支持。交互式运行 `bs install` 会打开一个 Clack 风格的多选列表，显示本机检测到的所有宿主，你可以一次勾选多个编辑器完成配置。

### 如何从 `v0.4.x` 安装升级到 `v0.5.0`？

先通过包管理器或 `bs update` 更新二进制文件，然后重新运行 `bs install`，将旧的多工具 MCP 配置与旧版 `node -e` 钩子迁移到统一的 `bs_run` 服务器与 `bs hook` 二进制文件。完整的已移除旧参数列表请参见 [UPGRADING.md](../../UPGRADING.md)。

### 升级后旧的 `hooks.json` 条目会如何处理？

重新运行 `bs install` 会将过时的钩子注册替换为直接指向 `bs hook` 的全新 `hooks/hooks.json` 定义。你不再需要仅为了运行会话启动钩子而安装 Node.js。

### `bs` 是否支持不依赖 `libdbus-1-dev` 的 Linux `musl` 静态构建？

支持。密钥环集成使用 `keyring` v4 的模块化原生后端，不会在 `x86_64-unknown-linux-musl` 上引入 `sync-secret-service` / `libdbus-1-dev` 等 C 依赖。如果运行时没有可用的系统密钥环，`bs auth` 会按设计失败关闭并返回 `KEYRING_UNAVAILABLE`。

### 如何从 PowerShell 或 Bash 测试 `bs mcp` stdio 服务器能否正常启动？

通过 `stdin` 向 `bs mcp` 发送 JSON-RPC `initialize` 请求和 `tools/list` 请求，或运行 [docs/mcp.md](../../docs/mcp.md) 中的快速 Python 冒烟脚本。你应当看到恰好返回一个工具（`bs_run`），其 `readOnlyHint: true`，且 `stderr` 零错误。

### Windows、macOS 和 Linux 上的二进制文件功能完全一致吗？

是的。全部 14 个 crate 在三大操作系统上编译出完全一致的 `bs_run` schema、53 个规范 action、数据包加载器与 JSON 错误信封。微小差异仅限于原生密钥环后端、规范缓存目录以及 Windows 特有的路径/句柄卫生机制（`inherit_handles`、8.3 禁用列表检查与重命名退避重试）。

## 3. `bs_run` MCP、`batch` 与 Token 预算

### 什么是单工具 `bs_run` MCP 架构？

`bs mcp` 不再往每条 LLM 提示词里注册数十个独立的 MCP 工具 schema，而是仅暴露一个名为 `bs_run` 的工具。调用方传入 `action`（**53** 个规范 action 之一）及紧凑的类型化参数或 `params_json`，在保留全领域能力的同时大幅降低空闲工具定义的 Token 开销。

### 为什么 Beast Search 将 48 个独立 MCP 工具替换为 `bs_run`？

即使 Agent 从未调用绝大多数工具，注册 48 个冗长的 JSON schema 也会在每一轮对话中白白消耗数千 Token。单个 `bs_run` 定义在上下文中极为紧凑，配合按需加载的 `action: "help"` 卡片（`<350` Token），还能消除较小或较快模型上的工具选择混淆。

### `bs_run` 声明了哪些 MCP 工具注解？

`bs_run` 声明 `readOnlyHint: true`、`destructiveHint: false` 与 `idempotentHint: true`。全部 53 个 action 在 MCP 模式下均强制遵循只读执行语义（例如 `watch` 与 `analytics` 仅检查状态，`skill_search` 除非显式允许否则拒绝意外磁盘写入）。

### `bs_run` 的 JSON schema 是否兼容 `strict: true` 函数调用校验器？

兼容。自动化 `jsonschema` 验证会确认 `bs_run` schema 避开了被严格结构化输出校验器拒绝的 `oneOf`、`anyOf` 与 `maxItems` 结构。每个已声明属性都遵循可预测的 JSON Schema 类型，严格函数调用 API 可直接接受而无需修改。

### `bs mcp` 声明了哪些 MCP 协议版本？

`bs mcp` 在 `initialize` 阶段默认使用 `2025-11-25`，并通过 `server/discover` 同时声明 `2026-07-28` 与 `2025-11-25`。静态发现与工具列表响应附带缓存 TTL 提示（`DEFAULT_CACHE_TTL_MS = 300_000`），避免不必要的重复加载。

### `action="help"` 如何将 Token 占用保持在极低水平？

以 `action: "help"`（可选 `topic` / action 名称）调用 `bs_run` 会返回一张不超过 `350` Token 的精简卡片，说明该 action 的用途、核心参数与最小示例。Agent 仅需为即将调用的那一个具体 action 支付参数文档的 Token 成本。

### 什么是 `BS_POLICY_PROFILE`、`BS_ALLOW_ACTIONS` 与 `BS_DENY_ACTIONS`？

它们是服务端启动环境变量，用于配置 `bs_run` 的 `ActionPolicy`。设置 `BS_POLICY_PROFILE=read-only` 会排除 `watch`、`analytics` 与 `local`；`BS_ALLOW_ACTIONS` 接收逗号分隔的允许列表；`BS_DENY_ACTIONS` 接收逗号分隔的拒绝列表。

### `ActionPolicy` 环境变量之间的优先级顺序是什么？

优先级严格为 `deny_actions` > `allow_actions` > `profile`。只要某个 action 出现在 `BS_DENY_ACTIONS` 中，即使它同时位于 `BS_ALLOW_ACTIONS` 或被 `BS_POLICY_PROFILE` 允许，也依然会被拦截。

### `v0.5.0` 中的 `bs_config` 发生了什么变化？

`bs_config` 已从 MCP 接口面中移除，因为允许 AI Agent 在运行时修改策略会破坏最小权限边界。策略过滤现在严格由宿主通过启动环境变量（`BS_POLICY_PROFILE`、`BS_ALLOW_ACTIONS`、`BS_DENY_ACTIONS`）控制。

### 什么是 `DEFAULT_MCP_MAX_CHARS`？为什么需要它？

`DEFAULT_MCP_MAX_CHARS` 为 `120_000` 字符。当调用方未显式传递 `max_chars` 与 `budget_tokens` 时，`bs mcp` 会应用此输出上限，以便在超大网页溢出 stdio JSON-RPC 帧限制前，干净地触发压缩与磁盘分页。

### `budget_tokens` 在各个 `bs_run` action 中如何工作？

传入 `budget_tokens` 会告知 `bs` 对工具输出执行压缩、重排打包或截断，使其近似适配该 Token 预算。这一机制在搜索、抓取、提取、研究与批处理工作流中保持一致，防止单个嘈杂网页撑爆 Agent 的上下文窗口。

### `max_chars` 与 `budget_tokens` 有什么区别？

`max_chars` 设定精确的字符硬上限，而 `budget_tokens` 以近似 LLM Token 数为目标并搭配更智能的结构压缩（保留标题、代码围栏与末尾游标元数据）。两者均严格遵守 UTF-8 字符边界，绝不会截断多字节字符。

### `text_only: true` 有什么作用？

启用 `text_only: true` 会剥离装饰性标记、冗余元数据样板与低信号格式。这是 Agent 在研究与查询循环中的推荐默认设置，仅保留清晰可读的事实内容。

### `wrap_untrusted: true` 有什么作用？

启用 `wrap_untrusted: true` 后，来自网页搜索、页面抓取、订阅源或本地文档的外部文本会通过 `delimit_untrusted` 包裹在显式的边界分隔符内。这为 LLM 宿主提供了清晰的结构信号，将检索到的被动数据与可执行指令分隔开。

### `PageCache` 如何对大型抓取文档进行分页？

`PageCache` 按 UTF-8 安全的字符偏移量（每页 `PAGE_CHARACTERS = 40_000`）切分超大响应，并返回游标，使调用方无需重新请求远程服务器即可读取后续片段。分页逻辑会将末尾游标页脚保留在截断范围之外，防止 Agent 丢失阅读位置。

### `css_selector` 还能利用 `PageCache` 吗？

可以。在 `v0.5.0` 中，`tools_exec.rs` 会将 `css_selector` 提取直接路由至 `PageCache`，而不再绕过缓存。这样 Agent 就能在同一份已抓取文档上快速检查多个片段或选择器，零重复网络流量。

### `PageCache` 响应中的 `snapshot_hash` 是什么？

`snapshot_hash` 是附加在缓存页面快照上的确定性内容哈希。它帮助 Agent 验证两次分页读取是否来自完全相同的捕获文档，或者底层网页是否在两次调用之间发生了更新。

### `SessionDedup` 在多轮搜索会话中起什么作用？

`SessionDedup` 会记录当前 MCP 会话中已经出现过的 URL，使后续重复的 `search` 或 `search_batch` 调用自动过滤重复链接。这既节省了上下文 Token，也引导探索转向新鲜的交叉印证来源。

### 什么是 `coerce.rs`？它如何帮助较小模型？

`coerce.rs` 在将请求分发给所属 Rust crate 之前，会归一化一些轻微的参数差异：例如字符串化的整数/布尔值、旧版工具别名或略微命名偏差的包装字段。当调用无法安全修复时，它还会检测冲突参数并生成自愈错误消息。

### 12 个 `params_json` 分组如何工作？

为了在 `strict: true` JSON schema 模式下保持顶层 `bs_run` schema 扁平且紧凑，各领域的专属可选参数可以作为 JSON 字符串传入 `params_json`。分发器会严格按目标 action 的预期 schema 校验解析后的对象，并对未知或冲突字段返回清晰诊断。

### 如果 Agent 在 `params_json` 中传入了格式错误的 JSON 会发生什么？

分发器会立即拒绝格式错误的 JSON，并返回包含 `code`、`message`、`did_you_mean` 与 `expected_schema` 的结构化 `ErrorEnvelope`。参数解析失败时，不会执行任何部分网络调用或副作用。

### 什么是 `bs_run` 的 `batch`？它最多支持多少步？

`batch` action 可在单次调用中执行最多 **32** 个步骤（`MAX_BATCH_STEPS = 32`）的有向无环图（DAG）。相互独立的步骤会并行运行，而存在依赖的步骤会等待通过 `depends_on` 与 `$prev.<id>` 引用的上游输出完成。

### `batch` 内部允许调用多少个叶子 action？

53 个规范 action 中有 **52** 个允许在 `batch` 步骤内部调用。`batch` 内部递归调用 `batch` 被显式禁止，以防止无界嵌套、栈耗尽或放大攻击。

### `batch` DAG 中的 `$prev.<id>` 插值如何工作？

为前置步骤分配唯一的 `id`，在后续步骤的 `depends_on` 列表中声明它，并使用 `$prev.<id>` 引用其输出。插值在 JSON AST 层面完成并执行正确的 JSON 转义，因此步骤 1 返回的恶意网页文本无法向步骤 2 注入任意 JSON 键或语法。

### 什么机制防止 `batch` 泄露密钥或跨越信任边界？

`batch` 强制执行按工具污点拦截（`is_taint_blocked_arg`）：来自不可信远程步骤的输出不能被注入到 `local.*`、`pkg.manifest`、`colors.from_image`、`design.lint`、`skill_search.{target,verify_pin}` 以及 `git.{target,subpath}` 的本地路径或敏感参数中：包括 `params_json` 内部。密钥脱敏机制也会在返回汇总步骤输出前剥离敏感凭据模式。

### 为什么不可信的 `fetch` 结果不能传入 `batch` DAG 中的 `local`？

允许远程网页内容决定本地文件路径会形成直接的提示注入至文件外泄攻击链。即使服务器运维者显式配置了 `allow_local_roots`，污点追踪也会无条件拦截该数据流。

### `batch` 和 `fetch_batch` 中的 `MAX_CONCURRENT_PER_HOST` 是多少？

`MAX_CONCURRENT_PER_HOST` 为 `2`。即便调用方请求了更高的全局 `max_concurrency`，`bs` 仍会限制针对同一主机名的并发请求数量，以避免打爆源站或立即触发 `429` 限流。

### `batch` DAG 执行的总超时时间是多少？

`total_timeout_ms` 默认为 `120_000` 毫秒（`2` 分钟）。这可以防止单个卡死的上游主机或过长依赖链无限期阻塞 Agent 回合。

### `batch` 运行期间 `outputs_by_id` 最多占用多少内存？

内存中的 `outputs_by_id` 映射上限为总计 `1 MiB`。这能在繁重的 32 步 DAG 下保持内存有界，同时仍为下游 `$prev.<id>` 步骤保留充裕的结构化摘要。

### `batch` 步骤中的 `select` 和 `compact` 有什么作用？

`select` 会在将结果传递至下一步或返回给模型前，仅提取你需要的 JSON 字段；`compact` 则会裁剪冗长的正文内容。两者结合可使 32 步研究工作流保持高速并严格控制在 Token 预算内。

### 何时应该使用 `search_batch` 而不是 `batch`？

当你只需要并行运行最多 **5** 条独立搜索查询（`MAX_BATCH_QUERIES = 5`）并一并查看排序结果时，请使用 `search_batch`。当你需要混用不同 action（例如 `search` → `fetch` → `extract` → `audit`）或 `$prev.<id>` 依赖串联时，请使用 `batch`。

### 何时应该使用 `fetch_batch` 而不是 `batch`？

当你已经手握最多 **8** 个具体 URL（`MAX_BATCH_URLS = 8`）并希望在每主机并发限制下并行下载提取时，请使用 `fetch_batch`。当 URL 依赖前置步骤或需要混用多个领域时，请使用 `batch`。

### `fetch_batch` 会作为独立 CLI 子命令暴露吗？

不会：`fetch_batch` 是一个 MCP `bs_run` action（在独立 CLI 表面上属于有文档记录的刻意省略，脚本通常可并行调用 `bs fetch` 或使用 `bs batch`）。全部 4 种 SDK 的功能对齐矩阵均明确记录了这一区别。

### `search` 的默认 `limit` 和最大 `limit` 是多少？

`DEFAULT_LIMIT` 为 `8` 条结果，每次查询的 `MAX_LIMIT` 为 `20` 条结果。返回 8 条精准排序的结果在大多数编程与研究查询的召回率和 Token 效率之间取得了最佳平衡。

### 搜索摘要在截断前最长可达多少字符？

`MAX_SNIPPET` 为 `500` 字符，超出后 `bs` 会在字符边界处干净地追加 `"…"`。这让搜索列表易于快速扫描，同时不会丢失包含查询词的核心句子。

### `map` 上的 `MAX_MAP_URLS` 和 `MAX_MAP_TIMEOUT_MS` 是多少？

`MAX_MAP_URLS` 为每次调用最多发现 `100` 个 URL，`MAX_MAP_TIMEOUT_MS` 为 `30_000` 毫秒（`30` 秒）。这些默认值确保站点地图绘制能够迅速返回结构化 sitemap 与链接图谱，不会无休止地爬取整个域名。

### `bs_run` 在压缩 Markdown 时会保留还是剥离代码围栏？

`bs-core::compact.rs` 在全部五个围栏扫描器上动态跟踪代码围栏宽度，因此绝不会在代码块中途切分而破坏下游 Markdown 渲染。信息字符串也会被清理为安全标识符字符（`[a-zA-Z0-9_+#.-]`，最长 32 字符）。

### `bs mcp` 如何处理 `no_fallbacks`？

当在 `McpConfig` 上启用 `no_fallbacks` 时，如果源站拦截了主抓取请求，`bs` 会跳过备用的链接预览 User-Agent 回退。在对合规性要求严格、需要单一 HTTP 策略的环境中请启用该选项。

### `bs mcp` 可以连接到外部 WebSocket CDP 端点吗？

`McpConfig` 包含一个可选的 `cdp_url`（`ws://` 或 `wss://`），仅供显式提供自有浏览器 DevTools 端点的调用方使用。默认情况下它为 `None`，Beast Search 100% 无浏览器运行。

### 当 `bs mcp` 通过 stdio 收到格式错误的 JSON-RPC 消息时会发生什么？

它会返回一个格式合规的 JSON-RPC 错误对象，不会让服务器循环崩溃，也不会污染同一条 stdio 流上的后续请求。`stdout` 始终严格保留给合法的 JSON-RPC 帧。

### `bs_run` 工具调用分发开销有多快？

在 `v0.5.0` 离线 MCP 基准测试中（`benchmarks/v0.5.0.json` 中连续 `200` 次 `bs_run` 调用），`bs mcp` 在 `42.77 ms` 内完成初始化，在 `0.84 ms` 内返回 `tools/list`，并以 `0.19 ms` 中位数（`p50`）与 `0.27 ms` `p95` 延迟处理完所有 `200` 次调用，RSS 为 `11.83 MiB`，`0` 错误。

### `bs mcp` 空闲占用多少内存？

`initialize` 之后，`bs mcp` 占用约 `10.86 MiB` RSS（`tools/list` 后为 `11.05 MiB`，完成 `200` 次离线 `bs_run` 调用后为 `11.83 MiB`）。这仅相当于典型基于 Chromium 的浏览器 MCP 服务器的极小一部分。

### `bs mcp` 在 `tools/list` 或只读 `bs_run` 调用时会向磁盘写入内容吗？

不会。`tools/list`、`status`、`help` 以及只读查询在磁盘上尚无状态文件时绝不会创建它们，严格遵循 `readOnlyHint: true`，并能在 `--read-only` Docker 容器中顺畅运行。

### 抓取非常大的 HTML 表格时 `DEFAULT_LIMIT` 与 `max_chars` 如何协作？

大型表格会保留对齐的 Markdown 管道表头（`| --- |`），拒绝纯布局嵌套表格，正确处理多行 `<thead>` 表头，并在应用 `max_chars` 或 `budget_tokens` 前截断过大的跨行单元格（`>200` 字符）。这既保留了表格可读性，又避免在嵌套 HTML 填充上浪费数千 Token。

### `bs mcp` 如何防止重复的 `bs_run` 响应溢出 stdio？

当调用方未指定显式限制时，每份输出正文都会经过 `DEFAULT_MCP_MAX_CHARS`（`120_000` 字符）以及 `compact_output` 压缩。如果调用方确实需要读取超大文档的其余部分，`PageCache` 会暴露确定性的字符偏移续读游标。

### `BS_POLICY_PROFILE=read-only` 与 `readOnlyHint: true` 有什么区别？

`readOnlyHint: true` 是描述 `bs_run` 全部 53 个 action 非变更契约的 MCP 协议注解。`BS_POLICY_PROFILE=read-only` 则更进一步，彻底禁用 `watch`、`analytics` 与 `local`，使 Agent 甚至无法检查本地文件、监控历史或使用统计。

### 我可以只禁用单个嘈杂或不需要的 action，而不必列出其余 52 个吗？

可以。在 MCP 服务器环境中设置 `BS_DENY_ACTIONS=local,osint`（逗号分隔）。因为 `deny_actions` 会覆盖默认完整配置，其余所有 action 都会自动保持可用。

### 我可以只为某个专用子 Agent 暴露极少数 action 吗？

可以。在该子 Agent 的 MCP 服务器配置中设置 `BS_ALLOW_ACTIONS=search,fetch,extract,docs`。之后只有这四个 action 会被执行，任何其他 `action` 都会返回干净的策略拒绝 `ErrorEnvelope`。

### `BS_ALLOW_ACTIONS` 与 `BS_DENY_ACTIONS` 如何与 `batch` 交互？

`batch` DAG 中的每一个步骤都会对照当前激活的 `ActionPolicy` 单独接受检查。Agent 无法通过将已被拒绝的 action 塞进 `batch` 步骤列表来绕过启动限制。

### `bs_run` 会自动归一化旧版 action 名称吗？

会的。`normalize_tool_name` 会将旧版分隔符或带连字符的 CLI 拼写（例如 `site-check` → `site_check` 或 `skill-search` → `skill_search`）干净地映射到规范的下划线 action 名称。

### `recipes/*.json` 与 `batch` DAG 有什么关系？

`recipes/` 中的每个文件都是一份精选、可复用的多步工作流蓝图，既可以直接用 `bs` 执行，也可以改写为 `bs_run` 的 `batch` DAG 调用。典型示例包括 `security-advisory-brief.json`、`founder-launch-scan.json` 与 `paper-code-audit.json`。

### 如何在 localhost 上安全地运行 Streamable HTTP MCP 服务器？

传入 `bs mcp --http --host 127.0.0.1 --port 8080 --auth-token "$BEAST_MCP_AUTH_TOKEN"`。除非你在前面显式部署了 TLS 终结与强鉴权，否则请始终绑定到 `127.0.0.1`（而非 `0.0.0.0`）。

### 设置 `--auth-token` 后，`bs mcp --http` 会接受未携带匹配 Bearer Token 的请求吗？

不会。缺失或不匹配配置 Bearer Token 的请求会在调用任何 `bs_run` action 之前立即被拒绝。

### 如果 `batch` 步骤在 32 步 DAG 执行到一半时失败怎么办？

根据步骤依赖关系，独立分支会继续完成，而依赖失败 `id` 的下游步骤会干净地报告上游故障，不会静默吞掉错误。每个步骤都会保留自身的结构化状态与错误信封。

### `WorkLimiter` 如何保护 `bs mcp` 免受过载影响？

`WorkLimiter` 会限制 MCP 服务器进程内的并发高开销操作。这可以防止突发并行工具调用耗尽操作系统套接字、文件描述符或内存。

### 读取离线数据源时 `bs_run` 的响应是否具有确定性？

是的。离线 action（`status`、`help`、`apis`、`free`、`fonts`、`colors`、`git`、`local` 以及缓存的 `PageCache` 切片）对相同输入始终产生稳定的结构化输出。

### `bs_run` 是否支持在 `fetch` 内部传递 `extract` 输出格式提示？

支持。调用方可以在 `fetch` 上请求 Markdown、纯文本或结构化格式（或直接委托给 `extract`），并直接针对缓存的 HTML 快照应用 `css_selector` 过滤。

### Agent 如何判断某个 action 的输出是否被截断了？

检查输出在截断正文片段之外的末尾分页/截断页脚。当 `PageCache` 中仍有剩余内容时，页脚会给出用于继续读取的精确下一个偏移量参数。

### 为什么 `bs mcp` 仅在请求时才包含 `onboarding_hint()`？

将 `show_onboarding_hint` 设为按需开启，可以避免往每个自动化 CI 或生产 Agent 会话中注入重复的欢迎文本。在首次运行时启用后，它会打印四个简洁选项（零密钥/OTP 提示），并说明如何通过 `bs config set first_run_seen true` 关闭提醒。

### 如何调试客户端当前看到的确切 `bs_run` action schema？

启动 `bs mcp`，发送一条 `tools/list` JSON-RPC 请求，并检查返回的 `bs_run` `inputSchema` 对象。你随时可以使用标准 Python `jsonschema` 对照 `strict: true` JSON schema 规则离线验证该 schema。

## 4. 全部 53 个规范 Action

### `search` action 有什么作用？

`search` action 零 API 密钥查询多个公开搜索引擎，返回经过排序和去重的标题、URL 与精简摘要。它默认返回 `8` 条结果（`MAX_LIMIT = 20`），摘要上限为 `500` 字符，确保响应紧凑地适配 Agent 上下文窗口。

### `search` 支持哪些参数与过滤器？

你可以传入 `query` 以及可选的 `limit`、`text_only`、`max_chars`、`budget_tokens` 和 `wrap_untrusted`，并通过 `params_json` 传入时效性、语言或站点范围等域名过滤器。当 MCP 内启用 `SessionDedup` 时，重复查询会自动抑制当前会话中已出现过的 URL。

### `search` 如何处理空结果、限流或离线模式？

当某个上游引擎返回 `429 Retry-After` 或软拦截时，`search` 会回退到健康的同级引擎，而非立即失败。在 `BS_OFFLINE=1` 下，它会返回整洁的离线错误信封，不会挂起在网络套接字上。

### `search_batch` action 有什么作用？

`search_batch` 在单次 MCP 调用中并行执行最多 `5` 条独立搜索查询（`MAX_BATCH_QUERIES = 5`），并将排序后的结果聚合返回。当你需要从多个角度覆盖同一主题（例如同时搜索文档、Issue 和更新日志）时，它能节省大量往返次数。

### 何时应该选择 `search_batch` 而不是 `batch`？

只要每一步都是彼此独立的网页搜索查询且结果之间没有依赖关系，就请使用 `search_batch`。如果后续步骤必须使用 `$prev.<id>` 抓取前置搜索发现的 URL，请切换到 `batch`。

### `fetch` action 有什么作用？

`fetch` 使用 TLS 指纹模拟与 SSRF 安全的 `PinnedResolver` DNS 绑定下载目标 HTTP/HTTPS URL，然后返回整洁的 Markdown、纯文本或原始 HTML。它会安全处理重定向，在跨域跳转时剥离敏感请求头，并逐跳对照被拦截的私有/元数据 CIDR 复查。

### `fetch` 如何与 `PageCache` 和 `css_selector` 交互？

抓取到的页面会保存在 `PageCache` 中，并按 UTF-8 安全的 `40_000` 字符切片与确定性 `snapshot_hash` 分页。传入 `css_selector` 会直接命中 `PageCache`，让你无需重复访问网络即可查询同一页面的不同 DOM 区域。

### 当 `fetch` 遇到被拦截或私有 IP 地址时会发生什么？

`bs-core::ssrf` 会拒绝回环地址、RFC 1918 私有网络、链路本地元数据端点（包括 `168.63.129.16/32`）、保留文档网段（`3fff::/20`、`2001:20::/28`）以及 IPv4 映射的 IPv6 绕过地址。它会在打开套接字前返回显式的 SSRF 错误信封。

### `fetch_batch` action 有什么作用？

`fetch_batch` 在单次 `bs_run` 调用内并发抓取最多 `8` 个 URL（`MAX_BATCH_URLS = 8`），同时强制执行 `MAX_CONCURRENT_PER_HOST = 2`。每个条目独立报告其提取正文或错误信封，因此单个缓慢或 `404` 页面不会丢弃其余七条结果。

### 为什么 `fetch_batch` 限制为 8 个 URL 且每主机 2 并发？

限制批处理大小和每主机并发数可以同时保护本地文件描述符预算和远程源站免遭意外请求风暴冲击。这也使合并后的响应规模保持在 `DEFAULT_MCP_MAX_CHARS` 的可控范围内。

### `extract` action 有什么作用？

`extract` 使用纯 Rust 确定性解析器将 HTML 页面、JSON、XML、CSV、TOML、YAML 以及文本层 PDF 转换为整洁的 Markdown 或结构化数据。它运行单一正文可读性修剪引擎（集成至 `prune.rs` 的 `dom_smoothie`），保留代码围栏完整性，并支持 `jaq-core` JSON 切片。

### `extract --mode structured` 返回什么内容？

传入 `--mode structured` 会提取结构化元数据、`JSON-LD`、Open Graph/Twitter 卡片、表格、hydration 数据块以及带置信度评分（`0.0..1.0`）的字段。它在本地内容或内联 HTML 快照上同样支持离线运行，零神经提取模型下载。

### `extract` 如何安全地执行 `jaq` 表达式？

`jaq-core`/`jaq-std`/`jaq-json` 求值强制执行严格的 AST 白名单，禁用无界循环（`while`、`until`、`repeat`）、递归炸弹和 I/O 函数。输入大小、输出数量与输出字节数均设有上限，确保恶意表达式无法卡死或耗尽内存。

### `map` action 有什么作用？

`map` 结合 sitemap、`robots.txt` 提示与有界链接遍历（在 `MAX_MAP_TIMEOUT_MS = 30_000` 内最多发现 `MAX_MAP_URLS = 100` 个 URL）来梳理站点 URL 层级。它会对 URL 执行激进归一化以跳过追踪参数和爬虫陷阱，并能识别存在的 `AGENTS.md` 文件。

### `map` 是否对发现的重定向目标执行 SSRF 检查？

是的。每个 sitemap 抓取和重定向跳转在进入爬取队列前都会经过 `PinnedResolver` 与 URL 归一化检查，确保恶意 sitemap 无法诱导 `bs` 探测内部主机地址。

### `research` action 有什么作用？

`research` 使用混合 BM25F 与倒数排名融合（RRF）、MinHash 去重以及 Token 感知打包，跨多条交叉验证的网页查询编排结构化、带引用的研究简报。它优先采信一手、新鲜且相互一致的论断，而不是复述单一低质量博客文章。

### `research` 如何处理 `--budget-tokens` 和 `--offline`？

传入 `--budget-tokens` 会使用头-中-尾保留策略与块级 `source_refs` 打包最具价值的证据，确保在紧缩预算下引用依然完整。在 `--offline` 下，`research` 严格基于已缓存或提供的信源工作，零外部网络流量。

### `research` 与单次 `search` 调用有何不同？

`search` 仅返回单条查询的扁平链接与摘要列表。`research` 则会扩展查询角度、对近乎重复的页面去重、检查跨信源共识、剥离样板噪音，并合成一份附带引用的研究包供立即推理使用。

### `batch` action 有什么作用？

`batch` 将最多 `32` 个工作流步骤作为 DAG 执行，支持 `id`、`depends_on`、JSON 转义的 `$prev.<id>` 插值、`select` 与 `compact`。相互独立的步骤会在 `MAX_CONCURRENT_PER_HOST = 2` 与 `120_000 ms` 总超时范围内并行执行。

### `batch` 可以递归调用自身吗？

不可以。递归 `batch` 被排除在 `BS_RUN_BATCH_ACTIONS` 允许的 `52` 个叶子 action 之外。在 `batch` 步骤内部调用 `batch` 会立即返回整洁的校验错误。

### `batch` 是否遵循 `allow_local_roots` 和污点拦截？

是的。来自远程步骤的输出会被标记为污点数据，无法插值到任何本地路径参数（`local.*`、`pkg.manifest`、`colors.from_image`、`design.lint`、`skill_search.{target,verify_pin}`、`git.{target,subpath}`）中。同时每个步骤也会独立对照 `ActionPolicy` 接受检查。

### `git` action 有什么作用？

`git` 可在本地或通过公开元数据检查仓库，提供架构解剖、PageRank 文件重要度、ADR 建议、语义实体 diff（`skeleton.rs`，零 C FFI）、提交历史查询（`--since`、`--author`、`--path`）以及 `estimated_tokens_saved` 回执。它还会呈现 `AGENTS.md` 以及变更日志/SemVer 规范检查结果。

### `git` 在 MCP 模式下是否受 `allow_local_roots` 门禁限制？

是的。`ingest`、`diagram` 与 `wiki` 均会对照 `allow_local_roots` 校验本地路径，且在路径位于允许根目录之外时零 `.exists()` 侧信道泄露。默认情况下（`allow_local_roots = []`），MCP 模式会干净地拒绝本地仓库检查，直到显式开启。

### `git` 如何处理密钥脱敏与缺失作者字段？

`git` 默认对检测到的密钥执行脱敏处理（除非通过 CLI 显式传入 `--no-redact`）。同时它会防御性地处理 `author: null` 提交，避免解析时 panic。

### `docs` action 有什么作用？

`docs` 从官方注册表与实时文档索引拉取最新的框架、库、语言与 API 文档，无需依赖模型过时的训练截止日期。它会针对查询提取简洁的 Markdown 片段与代码示例。

### 哪些离线或精选参考补充了实时 `docs` 查询？

除实时信源外，`docs` 还集成了覆盖开发者文档生态的模式与元数据，包括类似 `tldr-pages` 的精简示例、浏览器兼容性元数据与标准库参考。每次外部抓取均遵守 SSRF 检查（`PinnedResolver`）。

### 如果 `docs` 找不到精确匹配的包会发生什么？

它会返回整洁的候选建议与自愈式 `did_you_mean` 提示。`docs` 绝不会凭空捏造不存在的 API 签名。

### `pkg` action 有什么作用？

`pkg` 检查跨生态的软件包元数据、许可证、过期/安全信号与策略合规性。在 CLI 上它支持用于仓库供应链卫生的 `--sbom`、`--policy`、`--allow-copyleft` 和 `--lint-actions` 检查。

### 为什么当 `allow_local_roots` 为空时 `pkg` 的 `manifest` 会被拦截？

读取本地清单文件（`package.json`、`Cargo.toml`、`pyproject.toml`）会触及宿主文件系统。因此 MCP 模式与 `local` 一样强制执行 `allow_local_roots` 与污点拦截，避免未授权访问。

### `pkg` 在检查本地清单时能否干净地离线运行？

可以。当 `allow_local_roots` 包含项目目录时，静态清单与许可证策略检查可在不访问外部注册表的情况下离线完成。

### `dataset` action 有什么作用？

`dataset` 跨公共门户搜索开放数据集，并提供跨源重排与许可证可见性。它还会返回预览片段以及受现代数据目录元数据模式（所有者、字段模式、新鲜度）启发的启发式质量检查。

### `dataset` 会自动下载数十 GB 的训练文件吗？

不会。`dataset` 坚持只读和元数据优先：它只返回 URL、许可证、schema 与紧凑预览，由你显式决定是否以及在哪里下载完整文件。

### `apis` action 有什么作用？

`apis` 搜索精选公共 API 目录，覆盖数千个端点及其鉴权要求、HTTPS 状态、CORS 提示和分类筛选。它使用本地目录数据快速只读运行，因此发现成本为零网络延迟。

### `apis` 能否帮助寻找适合原型开发的零密钥 API？

可以。你可以直接筛选无需 API 密钥（`auth: none`）的 API，为脚本、Agent 或黑客松快速组装零成本起步技术栈。

### `free` action 有什么作用？

`free` 浏览精选的免费额度开发者工具、托管平台、数据库、CI 服务与开源替代品。它帮助团队搭建零成本架构，无需在过时的定价博客文章中翻找。

### `free` 在没有网络连接时能离线工作吗？

可以。由于它查询的是内置精选目录，`free` 可以在离线状态下瞬时响应并输出确定性的结构化结果。

### `ui` action 有什么作用？

`ui` 搜索精选 UI 组件库、主题预设、布局模式与面向转化的设计模块。它帮助 Agent 和开发者在编写前端代码前挑选无障碍、风格统一的组件方案。

### `ui` 是只读且支持离线的吗？

是的。它在本地查询内置设计目录，不会向项目写入文件，也不会发起外部网络请求。

### `fonts` action 有什么作用？

`fonts` 探索开源字体配对、可变字体元数据与流体 CSS 字阶建议。它严格聚焦于可立即用于生产环境的宽松许可 Web 字体。

### `fonts` 会把字体二进制文件下载到我的电脑上吗？

不会。`fonts` 仅返回元数据、CSS `@import`/配对建议和缩放比例，不会向磁盘写入 `.woff2` 或 `.ttf` 文件。

### `colors` action 有什么作用？

`colors` 生成无障碍配色方案、校验 WCAG 对比度并计算和谐色阶。它在本地严格执行配色检查与调色板评估。

### 为什么 `colors` 的 `from_image` 受 `allow_local_roots` 门禁限制？

因为 `from_image` 需要读取磁盘上的图像文件路径。MCP 模式会对照 `allow_local_roots` 校验该路径，并阻止来自 `batch` 的不可信 `$prev` 污点注入。

### `design` action 有什么作用？

`design` 从在线站点捕获间距、颜色令牌、排版层级与设计系统信号，或将本地设计令牌输入 lint 为结构化规范。它在设计审计与 Tailwind/CSS 令牌编写之间架起清晰桥梁。

### `design` 的 `lint` 在 MCP 模式下如何保障安全？

在检查本地文件路径时，`design` 会强制执行 `allow_local_roots` 与 `batch` 污点拦截。这确保远程 URL 内容无法被用来探测任意本地文件。

### `design` 需要无头 Chromium 吗？

不需要。它直接在纯安全 Rust 中检查抓取的 HTML/CSS，彻底避免浏览器启动延迟与 GB 级内存占用。

### `audit` action 有什么作用？

`audit` 对网页与站点结构执行 SEO、GEO（生成式引擎优化）、AEO（答案引擎优化）、无障碍、关键词缺口与静态安全清单审计。在 CLI 上，`--format sarif` 可通过 `serde-sarif` 导出标准 SARIF JSON。

### `audit` 是否包含被动式前端与 API 安全清单规则？

包含。其规则目录融合了针对 Schema.org/GEO 就绪度、HTML/meta 最佳实践、无障碍提示与常见 API 安全反模式的结构化规则，且不发送任何破坏性负载。

### 对非本人拥有的站点运行 `audit` 安全吗？

安全。`audit` 是严格被动式的：它像普通浏览器或爬虫一样读取公开 HTML、响应头和元数据，绝不执行漏洞利用尝试或主动模糊测试。

### `news` action 有什么作用？

`news` 使用纯 Rust `quick-xml`（拒绝 DTD/实体，深度 `<= 16`）与 `feed-rs` 聚合流式 RSS、Atom 与 JSON 订阅源，并提供趋势摘要和精选新闻源列表。它在 `bs-social::news` 中取代了旧的 `bs-news` crate。

### `news` 如何限制 OPML 订阅源扇出数量？

OPML 加载采用流式惰性索引，并将单次查询上限限制为 `25` 个订阅源（`truncated_feed_cap: 25`），同时显式标记回退 URL（`url_is_fallback: true`）。这防止了庞大的 OPML 目录拖垮单次搜索调用。

### `news` 能否抵御 XML 实体扩展（billion-laughs）炸弹？

能。`quick-xml` 解析会显式拒绝 `Event::DocType` 并阻止实体扩展。它还在所有订阅源和 OPML 源上强制执行严格的嵌套深度上限（`<= 16`）。

### `reddit` action 有什么作用？

`reddit` 使用并发回退级联（`MAX_CONCURRENT_PER_HOST = 2`）获取公开的 Reddit 帖子、主题与评论讨论。它能够清晰区分空结果列表（`[]`）与抓取失败/被拦截（`None`）。

### `reddit` 需要 Reddit API 密钥吗？

公开读取路径不需要强制 API 密钥。如果某个端点对未认证请求限流或拦截，`reddit` 会级联尝试允许的公开回退路由，若所有路由均受限则会返回如实的错误信封。

### `reddit` 如何处理超长评论串？

它会对类型化 `Comment` 条目去重，并保留最高信号的正文与嵌套评论。输出同时严格遵守 `budget_tokens` 与 `max_chars`，避免超长讨论帖撑爆 Agent 上下文。

### `youtube` action 有什么作用？

`youtube` 无需无头浏览器即可获取公开视频元数据、`oEmbed` 信息、章节、`heatMarkers`、Shorts/嵌入/直播 ID 归一化与字幕轨道。字幕 URL 会通过 Rust `1.101` 的 `field_with` 格式化在调试日志中脱敏。

### 当 YouTube 视频需要登录或 PO Token 时会发生什么？

`youtube` 绝不会静默失败或尝试绕过反爬门禁。它会报告显式状态标志（例如 `auth_or_challenge_gated` 或 `potoken_required`），让调用方立刻明白字幕或元数据为何不可用。

### `youtube` 会自动下载视频或音频媒体文件吗？

不会。`youtube` action 在 MCP 模式下保持元数据与文字稿优先；任何可选的 media-sidecar 工作流仅在 CLI 上由用户显式开启，不在默认只读调用范围内。

### `social` action 有什么作用？

`social` 读取公开微博客与联邦平台上的对话，包括 Bluesky、Mastodon、Lemmy、PieFed、Mbin、Misskey 与公开 Telegram `/s/` 频道。它将帖子归一化为统一 schema，方便跨平台监测。

### `social` 会绕过登录墙或私密账号吗？

不会。公开端点零密钥可用；受限平台会如实返回受限/需认证状态，除非用户已通过 `bs auth` 显式配置了可选的手动小号会话。

### `doomscroll` action 有什么作用？

`doomscroll` 围绕某个主题在近期的公开科技、社交与社区讨论中生成高速、高信号的脉搏摘要。它会对跨平台转发的链接去重并排列新兴话题，无需调用 LLM 综合。

### `doomscroll` 如何避免返回嘈杂的跑题垃圾信息？

它将多源新鲜度过滤与 URL 归一化相结合。同时借助域名多样性上限及紧凑摘要截断，让你在一次调用中就能获得清晰的概览。

### `intent` action 有什么作用？

`intent` 利用确定性情感与意图信号（`BuyingIntent`）在公开论坛和社区中识别购买意图讨论、功能抱怨、用户痛点与产品对比。它非常适合用于产品验证和竞品研究。

### `intent` 是否适合用来寻找开源替代品？

非常适合。它与精选开源替代品索引及社区抱怨信号配合顺畅，可以快速发现用户对某个工具的不满之处以及大家推荐的替代品。

### `communities` action 有什么作用？

`communities` 发现与特定细分领域或关键词相关的活跃公开社区、论坛、subreddit 与公开服务器。它返回简洁描述、活跃度信号与直达 URL。

### `communities` 的结果是否保证公开且只读？

是的。`communities` 仅索引可公开检索的社区目录与元数据，绝不会加入服务器、发送消息或触及仅限邀请的私密群组。

### `media` action 有什么作用？

`media` 搜索采用宽松许可证的免费图库照片、视频、矢量图与图标，适用于网站、演示文稿和原型制作。每条结果都会保留署名/来源元数据，方便你在发布前核实使用权利。

### `media` 在 MCP 模式下会向磁盘写入图像或视频文件吗？

不会。它严格以只读方式返回结构化元数据、尺寸、许可证说明与 URL。

### `music` action 有什么作用？

`music` 从精选来源搜索开放/公开音乐曲目、歌词参考、网络电台与免费音效（SFX）。它仅返回元数据与来源链接，不会自动下载音频文件。

### `music` 的结果是否默认允许商用？

不默认。由于许可证因曲目和提供方而异（例如 CC0、CC-BY 或仅限预览），在将音频嵌入商业发布前，请务必核查返回的许可证/署名链接。

### `papers` action 有什么作用？

`papers` 搜索学术预印本与文献索引，涵盖 arXiv、bioRxiv、medRxiv、Crossref 与 OpenAlex，返回摘要、作者、DOI 与来源链接。它支持干净的引用导出辅助功能，如 BibTeX 与 RIS。

### `papers` 如何对预印本与已发表期刊版本去重？

它会跨信源归一化 DOI、标题与作者列表。这样可以避免同一篇论文的预印本与 Crossref 正式记录在紧张的 Token 预算中占用重复结果位。

### 当论文存在付费墙时 `papers` action 会怎么做？

它会如实返回官方元数据、摘要、DOI 以及可用的开放获取链接。`papers` 绝不会尝试绕过出版商付费墙或登录墙。

### `patents` action 有什么作用？

`patents` 搜索公开专利记录与元数据，用于现有技术扫描、受让人查询与申请时间线分析。它返回整洁的结构化摘要与规范来源 URL，无需订阅专有专利数据库。

### `patents` 是否提供自由实施（FTO）法律意见？

不提供。`patents` 仅呈现公开研究记录；在做侵权或排查决策前，请务必咨询具备资质的专利律师。

### `books` action 有什么作用？

`books` 搜索公开图书目录与类 Open Library 元数据，返回书名、作者、ISBN、出版年份与开放获取预览。它在 Agent 工作流中保持简洁且元数据优先。

### `books` 会下载受版权保护的全文电子书吗？

不会。它严格仅返回书目元数据、标识符以及合法的公开或开放获取链接。

### `academia` action 有什么作用？

`academia` 发现高校、研究机构（通过 ROR）、奖学金、入学考试、交换项目以及开放获取期刊（DOAJ/OpenAIRE）。它非常方便准留学生、研究人员与资助规划者全球对比项目。

### `academia` 的数据源是否均为公开且零密钥？

是的。所有默认的 `academia` 端点均依赖开放公共注册表与精选目录，无需任何付费 API 密钥。

### `jobs` action 有什么作用？

`jobs` 使用纯 Rust ATS 解析器（包括 `quick-xml` XML 订阅源、JSON-LD 招聘结构化数据与多招聘板代号目录）、零 LLM 分面过滤与 `bs jobs --analyze` 汇总统计，搜索实时公开招聘板。

### `jobs` 如何保持 ATS 招聘板查询快速且有界？

它从经核验的目录与 `sources/ats.toml` 按需惰性加载招聘板代号。同时会限制每主机并发数，并拒绝如 `workable.xml` 等 XML 源中的 DTD/实体炸弹。

### `jobs` 会自动投递简历或存储简历吗？

不会。`jobs` 严格为只读公开岗位发现；它绝不会提交申请、创建账号或处理个人简历。

### `startups` action 有什么作用？

`startups` 使用精选 `sources/startup-directories.toml` 定义追踪新品发布与公开初创公司目录。它也覆盖发布平台与早期公司档案检索。

### `startups` 需要付费的商业数据库订阅吗？

不需要。它直接查询公开目录、发布订阅源与开放元数据来源，零强制 API 密钥。

### `investors` action 有什么作用？

`investors` 查询公开投资者名录、VC/天使投资人关注领域与公开监管申报文件。它帮助创业者研究投资主题契合度，而无需抓取私密联系人数据库。

### `investors` 是否符合只读公开数据规范？

符合。它仅呈现公开发布的机构档案、申报文件与目录：绝不会绕过登录门禁或猜测私人电子邮箱。

### `sponsors` action 有什么作用？

`sponsors` 发现活跃的活动、Newsletter、开源项目与会议赞助商，以及公开赞助页面与往届赞助名单。它帮助主办方高效定位现实可行的合作伙伴线索。

### `sponsors` 会自动发送冷邮件外联吗？

不会。它严格仅限只读发现；任何外联沟通都在 Beast Search 之外由你自己的审核流程完成。

### `maps` action 有什么作用？

`maps` 执行公开的本地地点与商家发现，返回位置详情与分类。它也提供网站检查（例如 CLI 上的 `--missing-website` 可用来发现未登记网站的本地商家）。

### `maps` 需要专有地图 API 的计费密钥吗？

不需要。默认的 `maps` 查询使用开放公共地理/地点数据源，因此本地发现开箱即用且零密钥。

### `visas` action 有什么作用？

`visas` 检索旅行与签证要求参考信息，并优先展示官方政府页面（`is_official_gov_url`）。它会将权威使领馆与移民局链接排在次要博客摘要之前。

### 在预订国际行程前可以仅依赖 `visas` 吗？

不可以。签证规则变化频繁；请使用 `visas` 直达官方政府门户，并务必向目的地使领馆或航空公司确认最终入境要求。

### `shop` action 有什么作用？

`shop` 跨地区对比公开商品列表，提供汇率换算价格、库存信号与受限市场检测（`detect_gated_marketplace`）。它还支持通过公开搜索来源查询专用电子元器件。

### `shop` 如何处理带有反爬挑战的购物平台？

`detect_gated_marketplace` 不会尝试绕过反爬保护。它会干净地标记受限页面，并聚焦于开放可读的商品列表与元数据订阅源。

### `shop` 会下单或存储支付凭据吗？

不会。`shop` 严格仅限只读价格与商品研究：绝不会触及结账流程、购物车或信用卡信息。

### `deals` action 有什么作用？

`deals` 查找公开折扣、促销与降价信息，同时通过 `BLOCKED_COUPON_FARM_DOMAINS` 过滤低可信度优惠券农场。在 CLI 上你可以用 `--max-price` 等参数限定结果范围。

### 为什么 `deals` 会屏蔽已知的优惠券农场域名？

优惠券农场站点会用过期或伪造的促销码淹没搜索结果并浪费上下文 Token。将其过滤掉可以浮现更高信号价值的零售商官方页面与社区验证折扣。

### `watch` action 有什么作用？

`watch` 使用 `WatchStateStore` 追踪被监控 URL 的变化、价格波动、补货状态与 JSONPath/CSS 页面差异。在 CLI 上支持多规则表达式；在 MCP `bs_run` 模式下以只读方式检查监控状态。

### `WatchStateStore` 如何在 Windows 上避免文件损坏竞争？

`WatchStateStore::save()` 会写入带唯一 PID/序列号作用域的临时文件，而非固定 `.tmp` 名称。它还应用了 Windows 重命名退避重试，防止并发更新或杀毒软件扫描导致状态损坏。

### `BS_POLICY_PROFILE=read-only` 会禁用 `watch` 吗？

会的。尽管 `bs_run` 的 `watch` 仅读取现有监控状态，但设置 `BS_POLICY_PROFILE=read-only` 会将 `watch`、`analytics` 与 `local` 一并排除，以实现最小暴露面部署。

### `prospects` action 有什么作用？

`prospects` 呈现 `sources/leads.toml` 中定义的、符合道德规范的公开 B2B/B2C 公司信号、购买意图与公开目录线索。它聚焦于公开企业活动，而非侵入式个人画像。

### `prospects` 是否仍支持其领域级 `--mode` 参数？

支持。`v0.5.0` 移除的仅仅是已过时的 MCP 服务器暴露 `--mode` 参数。`prospects` 内部的领域级参数依然完整保留且不受影响。

### `safety` action 有什么作用？

`safety` 跨 `sources/safety.toml` 中配置的 `26` 个精选公开来源检查全球消费者召回、药品标签、定价参考与食品安全警报。它专为消费者、家长和合规人员快速核查而设计。

### `safety` 如何处理缓存的 `200 OK` HTML 错误页面？

`bs-social::safety` 会防范政府门户返回的欺骗性软 404 和缓存 `200-OK` HTML 错误页面。这可以避免将故障响应误读为“未发现召回”。

### `safety` 可以替代医疗或监管意见吗？

不可以。它仅聚合公开的官方召回与标签订阅源以供信息核验；遇到紧急安全决策时请咨询医疗专业人员或官方机构通告。

### `legal` action 有什么作用？

`legal` 使用 `sources/legal.toml` 检索 `7` 个司法管辖区的官方法律法规与公开判例（包括 EUR-Lex SPARQL 与结构化 HUDOC JSON 端点）。它直接返回法条/判例引文与链接。

### `legal` 会编造判例引用或法律摘要吗？

不会。每条结果都直接来源于检索到的公开法律端点，并保留规范 URL 与标识符，方便你独立核实原文。

### `legal` 是执业律师的替代品吗？

不是。请将 `legal` 用于快速查找一手法律来源与引文，切勿将其视为正式法律意见。

### `v0.5.0` 新增的 `markets`（`#53`）action 是什么？

`markets` 是 `v0.5.0` 引入的第 53 个规范 `bs_run` action。它基于 `sources/{finance,markets,trade}.toml` 提供跨 `6` 大洲 `48–70+` 个国家的只读全球宏观、央行、贸易、SEC 申报、股票标识符、加密/DeFi、预测市场与制裁名单查询。

### `markets` 支持哪些参数并处理哪些特殊的上游特性？

在 CLI 上，`bs markets` 接受 `--country`、`--category`、`--limit` 与 `--offline`。底层还处理了真实的各类上游特性，例如 `BNM` 的 `Accept` 请求头、`BCRP` 的 `text/html` 响应、`CBR` 的 `windows-1251` 解码、`PortWatch` 的 HTTP-`200` 限流载荷、`SEC EDGAR` 的 User-Agent 与 10 req/s 规则，以及流式制裁名单（`OFAC`、`UN SC`、`UK FCDO`）。

### 为什么每个 `markets` 响应都包含免责声明？

由于 `markets` 暴露金融、宏观、加密与制裁参考数据，它强制以只读方式执行。响应中附加强制性信息免责声明，明确指出输出为公开数据查询结果，不构成金融或投资建议。

### `osint` action 有什么作用？

`osint` 对用户名、域名、RDAP、证书透明度日志、被动 DNS、BGP/ASN 元数据、Wayback 快照以及 IOC/哈希分类（`lemmeknow` 模式）执行被动式公开身份与基础设施查询。它严格保持被动与非破坏性。

### `osint` 是否将第三方用户名规则列表直接打包进二进制文件？

不会。庞大的社区规则集通过 `bs sources sync` 作为 Tier-B 运行时数据包动态加载，并伴随 SHA-256 校验与整洁的 `--offline` 回退，从而保持核心二进制精简与许可证清晰。

### `osint` 是否包含不泄露真实密钥的密钥检测能力？

包含。受基线白名单扫描器启发的静态密钥规则会在 `redact.rs` 与安全报告中安全地标记意外出现的凭据模式，而不会在调试日志中回显原始密钥值。

### `vuln` action 有什么作用？

`vuln` 查询漏洞与安全公告订阅源，包括 NVD 2.0（支持 CVSS v4.0）、CISA KEV、EPSS、OSV、GHSA、CIRCL、ENISA EUVD、`deps.dev` 与 `endoflife.date`。在 CLI 上支持 `--sbom-file` 将项目依赖与已知 CVE 进行关联。

### `vuln` 如何为关键漏洞排定优先级？

`vuln` 将 CVSS 严重级别与 CISA KEV（已知被利用）标记及 EPSS 利用概率评分相结合。这帮助团队优先处置正遭积极利用的缺陷，而不是低风险的理论公告。

### `vuln` 会利用漏洞或主动扫描目标服务器吗？

不会。它严格仅在公开漏洞数据库上执行只读公告查询与 SBOM 关联分析。

### `site_check` action 有什么作用？

`site_check` 被动检查网站的 HTTP 安全响应头、TLS 详情、DoH DNS 记录、隐私/追踪器信号（使用运行时缓存的 URL 清理规则）以及 `sources/threat_feeds.toml` 中配置的公开威胁拦截列表（上限 `16 MiB`）。

### `site_check` 对不可信 URL 是否保持被动且安全？

是的。所有出站检查均遵守 `PinnedResolver` SSRF 防护、线性非 ReDoS 正则匹配以及必要时禁用重定向解包，防止恶意目标劫持扫描器。

### `skill_search` action 有什么作用？

`skill_search` 在 `20+` 个公开注册表中发现 AI Agent 技能与 MCP 服务器。在安装前，它会被动检查这些技能是否存在危险权限、可疑脚本或篡改痕迹。

### `skill_search` 在 MCP 模式下会意外写入锁定文件吗？

不会。在 `v0.5.0` 中，MCP `skill_search` 严格遵循 `readOnlyHint: true`，拒绝意外磁盘写入。本地目标（`verify_pin`、`LocalDir`、`ZipArchive`、`McpJson` 通过 `target` 传入）同样严格受 `allow_local_roots` 与 `batch` 污点拦截约束。

### 为什么在安装技能前应当先用 `skill_search` 检查它？

第三方 Agent 技能会在你的编程环境中执行指令乃至 Shell 命令。静态检查能在其触达 IDE 前提前捕获混淆载荷、过宽的文件系统假设以及意外的外部端点。

### `local` action 有什么作用？

`local` 使用纯 Rust `grep-searcher` 与 `grep-regex`、`tantivy` `0.27` 索引、文件元数据/EXIF/XMP/ICC `--props`、重复文件检测、离线卷快照、IOC `--scan` 以及本地 AI 会话历史检查（`sessions=true`）来搜索和检查磁盘文件。

### 为什么 `local` 在 MCP 模式下默认禁用？

因为 `allow_local_roots` 默认为空数组 `[]`，每次 `local` MCP 调用：包括 `props`、`scan` 与 `sessions`：都会以 `LOCAL_ROOT_DENIED` 失败关闭，直到宿主运维者显式允许特定目录。即便在允许根目录内部，敏感 OS/凭据路径与 Windows 8.3 绕过仍被严格拦截。

### `local` 会引入 BoringSSL 或网络依赖项吗？

不会。`bs-local` 刻意保持零 `wreq`/BoringSSL 依赖，确保本地文件系统搜索保持小巧、快速且严格离线。

### `analytics` action 有什么作用？

`analytics` 检查本地存储在 `redb` 中的命令/工具使用计数、延迟与保留状态，使用 CSPRNG 每日轮换盐值、`HMAC-SHA256` 哈希与 90 天 TTL。在 MCP `bs_run` 模式下，`analytics` 严格只读。

### 如果尚无数据库文件，`analytics` 会创建吗？

不会。只读 `analytics` 检查在磁盘上无文件时不会创建 `redb` 文件，确保 `--read-only` Docker 容器和全新安装环境一尘不染。

### `status` action 有什么作用？

`status` 返回与 `bs status --json` 一致的紧凑离线健康快照，包括二进制版本、规范数据/缓存路径、Tier-A/Tier-B 数据包校验状态、`redb` 可用性以及 **7 字段 `RuntimeAssetsStatus`**（`probe_runtime_assets_status`）。

### `status` 会发起任何网络请求吗？

不会。`status` 严格离线运行，中位数仅约 `34 ms`（`benchmarks/v0.5.0.json`），且绝不会打印密钥或认证令牌。

### `help` action 有什么作用？

`help` 返回一张紧凑的发现卡片（`<350` Token）。它用于描述 `bs_run` action 目录，或展示某个指定 action 的精确参数与最小示例。

### 为什么 Agent 应当调用 `action="help"` 而不是猜测参数？

调用 `help` 的 Token 成本低于重试一次格式错误的调用。它能确保 Agent 看到当前 `v0.5.0` 二进制文件的精确规范参数名、`params_json` 键名与只读约束。

## 5. 安全、SSRF、隐私与 `bs auth`

### Beast Search 如何在整个工作区强制保障内存安全？

全部 14 个库 crate 根文件外加 `bs-cli/src/main.rs` 均声明了 `#![forbid(unsafe_code)]`，并由 `Cargo.toml` 中的 `[workspace.lints.rust] unsafe_code = "forbid"` 进一步加固。这彻底消除了 Beast Search 自身代码中的裸指针未定义行为，使项目在 Edition 2024 与 MSRV `1.101` 下易于审计。

### 发布配置中的 `trim-paths = "object"` 是什么？为什么重要？

Beast Search 使用 Rust `1.101.0` 构建发布二进制文件，并在 `[profile.release]` 中启用了 `trim-paths = "object"`。从目标文件中剥离本地构建目录路径可防止宿主用户名或绝对工作区路径泄露至分发二进制文件中，并提升构建可复现性。

### SSRF 防护如何保护出站 HTTP 请求？

出站抓取仅接受 `http://` 与 `https://` 协议，`bs_core::ssrf` 会拒绝回环、私有、链路本地、CGNAT、唯一本地 IPv6、IPv4 映射 IPv6、NAT64、6to4 与云元数据网段。每个 URL 在打开套接字前均会经过校验，因此即使查询或网页提供了恶意链接，内部网络资源也始终不可达。

### Beast Search 能否抵御 DNS 重绑定攻击？

能。DNS 响应会在建立连接前完成解析与校验，并将经验证的 IP 地址直接绑定到 HTTP 客户端连接。如果某主机名混用公有与私有地址，请求会立即被拒绝，而不会发起竞态的第二次 DNS 查询。

### HTTP 重定向如何接受 SSRF 校验？

每一次重定向跳转都会被拦截，并与初始 URL 一样重新接受协议、主机名与绑定 IP 校验。重定向链长度也限制为 `MAX_REDIRECTS = 5`，防止无限重定向循环及跳向回环或元数据端点的越界跳转。

### `bs-sdk` 中的 Webhook 目标是否也会接受 SSRF 检查？

是的。`WebhookHook` 在调用其 `WebhookTransport` 之前会先调用 `bs_core::ssrf::validate_url`，且 `bs_core::ssrf::is_public_ip` 在 CLI/MCP 抓取与 SDK Webhook 投递之间共享。这防止了出站钩子通知被滥用来探测内部服务。

### SSRF 过滤器会拦截哪些 IPv6 过渡网段？

除了标准的回环（`::1`）和唯一本地（`fc00::/7`）之外，过滤器还会检查 IPv4 映射 IPv6 地址（`::ffff:0:0/96`）、NAT64（`64:ff9b::/96`）与 6to4 前缀（`2002::/16`）。内嵌的 IPv4 地址会被提取出来并对照完整的 IPv4 黑名单校验，避免编码后的私有目标绕过检查。

### 为什么拒绝 `file://`、`gopher://` 和 `data:` 等非 HTTP 协议？

允许任意协议会把网页搜索或抓取工具变成读取本地文件或走私协议的入口。将网络抓取器严格限制为 `http://` 和 `https://`，能让远程检索与本地文件系统操作保持清晰隔离。

### 默认的 `allow_local_roots = []` 如何工作？

默认情况下，MCP 服务器附带空的 `allow_local_roots` 列表，这意味着每个本地路径 MCP action 都会以 `LOCAL_ROOT_DENIED` 失败关闭。在你于配置中显式将特定目录加入白名单前，`bs_run` 无法读取你文件系统中的任何内容。

### 哪些 MCP action 受 `allow_local_roots` 门禁限制？

所有本地路径分支均接受统一门禁控制：`local`（含 `props`、`scan` 与 `sessions`）、`git`（`ingest`、`diagram`、`wiki`）、`skill_search`（`target`、`verify_pin`）、`pkg.manifest`、`colors.from_image` 与 `design.lint`。不存在绕过白名单检查的隐藏回退，且 `git` 会避免在被拒绝路径上暴露 `.exists()` 侧信道神谕。

### `batch` 中的按工具污点拦截可以防止什么？

当 `batch` DAG 将不可信的网页抓取与下游 action 混合时，按工具污点检查会阻止间接本地路径参数（`manifest`、`from_image`、`verify_pin`、`local_dir`、`zip`、`mcp_json`、`lint`、`target`、`subpath`、`props`、`scan`）接收被污染的输入。这阻断了受提示注入影响的网页内容在同一 DAG 内转向本地文件检查的路径。

### 哪些敏感文件名和目录始终会被拒绝？

即使在白名单目录内部，严格的黑名单也会以 `SENSITIVE_PATH_DENIED` 拦截 `.git`、`.ssh`、`.env*` 与常见凭据存储。路径检查还会规范化目标并防御符号链接循环、NTFS 备用数据流（ADS）与 TOCTOU 替换竞争。

### Beast Search 如何在 Windows 和 Unix 上处理符号链接逃逸？

本地路径守卫会解析符号链接，并确认规范化后的真实目的地仍位于 `allow_local_roots` 显式配置的根目录内部。指向根目录之外的链接，或形成自循环的链接链，均会在打开文件内容前被拒绝。

### Windows 上的 NTFS 备用数据流（ADS）是否会被拦截？

是的。本地路径校验器会拒绝 Windows NTFS 备用数据流语法（例如 `file.txt:stream`），防止调用方走私读取隐藏数据流或绕过 NTFS 卷上基于扩展名的黑名单规则。

### 为什么 Beast Search 为挑战验证内置了 QuickJS-NG 沙箱？

部分公开网页在提供 HTML 前会返回轻量级 JavaScript 验证挑战。在隔离的 QuickJS-NG 运行时内执行这些挑战，能让 `bs` 干净地解决受支持的检查，而无需启动沉重的浏览器进程或暴露宿主机。

### 哪些资源限制约束着 QuickJS-NG 挑战沙箱？

内置 QuickJS-NG 引擎运行在 `16 MiB` 堆上限、`256 KiB` 栈上限与 `5 s` 硬中断超时之内。它对文件系统、网络套接字、子进程和宿主环境变量的访问权限均为零。

### `--wrap-untrusted` 如何缓解提示注入？

启用 `--wrap-untrusted` 会将抓取的网页文本包裹在显式的不可信数据边界分隔符内，并中和远程内容中的分隔符逃逸序列。下游语言 Agent 借此能更可靠地区分工具指令与第三方网页正文。

### 应该在 Agent 配置中保持 `wrap_untrusted: true` 开启吗？

是的，每当抓取页面进入 Agent 上下文窗口时，强烈建议在 `bs_run` 请求中将 `wrap_untrusted: true` 设为默认值。它仅增加极少的 Token 开销，却能提供针对间接提示注入的清晰结构防线。

### Beast Search 如何限制 HTTP gzip 和 deflate 解压大小？

流式 HTTP 响应将 gzip 解压上限设为 `64 MiB`，避免极小的压缩载荷（解压炸弹）耗尽宿主内存。当远程服务器超出该上限时，解码会立即中止并返回结构化的大小超限错误。

### `bs skill-search` 检查 zip 压缩包时有哪些防护？

Zip 检查强制执行 `16 MiB` 未压缩提取上限，同时严格拒绝路径穿越（`..`）、绝对路径与 Windows 盘符条目。可疑压缩包会在写入提取文件或解析超大载荷前直接失败。

### `bs colors --from-image` 中的 PNG 与图像载荷如何得到保护？

配色提取在 `32 MiB` 解压保护上限下读取图像载荷，并检查截断的 `FDICT` zlib 文件头。这防止了畸形或恶意构造的图像在调色板分析期间占满 CPU 或内存。

### 校验和解压 `bs update` 归档时适用哪些大小限制？

自更新对下载的 `.sha256` 校验文件强制实施 `16 KiB` 上限，对发布 tarball 和 zip 归档强制实施 `128 MiB` 提取上限。摘要核验通过后才会执行原子二进制替换，因此损坏或截断的更新绝不会覆盖你正在正常工作的可执行文件。

### `quick-xml` 如何抵御 XML 实体攻击？

Beast Search 使用流式 `quick-xml`（禁用 `overlapped-lists`），并显式拒绝 `Event::DocType` 声明、实体扩展技巧以及超过 `16` 层的嵌套深度。这保护了 RSS/Atom 订阅源、sitemap 和 XML 目录免受 billion-laughs 膨胀与深度递归卡死攻击。

### `ruzstd` Tier-A 数据包如何安全解码？

`10` 个内置 Tier-A 数据包由纯 Rust `ruzstd`（禁用 `dict_builder`）而非自定义 C 绑定解码。结合 `15 MiB` 的总包体上限（`v0.5.0` 实际仅 `636,640 B`），数据包加载保持确定且内存安全。

### `jaq-core` 在切片结构化数据时如何保持沙箱隔离？

由于 `jaq-core` 不暴露原生指令燃料限制，Beast Search 强制执行 AST 白名单，禁用 `while`、`until`、`repeat` 与无界递归。它同时剥离了 I/O 函数，并对输入字节数、输出数量/字节数及递归深度施加上限。

### `bs mcp --http` 默认是否需要身份认证？

需要。运行 `bs mcp --http` 默认绑定到回环地址并强制要求 Bearer 认证，除非你通过 `--no-auth` 显式退出。这一设计防止将本地搜索服务器意外暴露给不可信的局域网设备或跨源浏览器脚本。

### 哪些 HTTP 加固头与限制保护 `bs mcp --http`？

HTTP MCP 传输层会以 `403` 拒绝意外的 `Origin` 请求头，强制执行 `Host` 白名单防范 DNS 重绑定，将传入请求限制在 `1 MiB` 内，施加限流保护，并将流式响应体截断在 `2 MiB`。超大工具输出会干净地溢出至隔离的临时文件并附带截断提示。

### 为什么将 `bs_run` 声明为 `readOnlyHint: true` 和 `destructiveHint: false`？

`bs_run` 暴露的全部 `53` 个规范 action 均执行只读搜索、提取、分析或受白名单约束的本地检查，绝不修改用户仓库或系统状态。声明 `readOnlyHint: true`、`destructiveHint: false` 与 `idempotentHint: true` 让 MCP 宿主能够安全地自动批准只读工作流而不授予写权限。

### Beast Search 会向远程发送遥测、分析或使用心跳吗？

默认没有任何远程遥测离开你的机器。Beast Search 坚持零密钥、本地优先，仅向完成你所调用命令所需的公开 API、订阅源或 URL 发起出站 HTTP 请求（除非禁用，否则仅含可选的固定哈希运行时资产获取）。

### 什么是本地分析 spool 和 CSPRNG 每日盐值？

记录在磁盘上的本地分析事件会使用 CSPRNG 生成的 `daily_salts` 进行哈希，使标识符干净轮换且无法通过公开的硬编码密钥反推。spool 模式已与 `redb` 存储统一，确保排空处理的记录一致且不静默丢失。

### 既然 Beast Search 是零密钥的，为什么还需要 `bs auth`？

核心搜索、抓取、文档、论文、本地搜索、招聘、OSINT 与 YouTube 均可在零密钥、零登录状态下使用。`bs auth` 严格是一个可选的、失败关闭的辅助工具，供选择为受登录限制的非 YouTube 社交读取提供专用小号凭据的用户使用。

### `bs auth` 支持哪些平台？

`bs auth` 接受五个可选的只读平台代号：`x`、`instagram`、`linkedin`、`facebook` 与 `tiktok`。传入任何其他名称都会返回 `UNSUPPORTED_PLATFORM` 及退出码 `2`。

### 使用 `bs auth` 存在哪些服务条款（ToS）风险？

非官方的只读社交认证可能违反平台服务条款、触发限流或导致账号被封禁。切勿存储你的主用个人或工作账号 Cookie；如决定启用，请仅使用一次性的备用小号，详见 [`docs/auth.md`](../../docs/auth.md)。

### 为什么 `bs auth set` 要求传入 `--accept-tos`？

强制要求 `--accept-tos` 可以防止在未经人工明确知晓平台风险的情况下，意外或自动化地存储非官方社交凭据。省略该参数会以 `TOS_NOT_ACCEPTED`（退出码 `2`）失败关闭。

### 为什么不能将 Cookie 或 Token 直接作为 CLI 参数传递？

原始 CLI 参数会泄露到 Shell 历史文件和可被其他进程或日志读取的操作系统进程列表（`ps`、任务管理器）中。`bs auth set` 严格仅通过 `--stdin` 或 `--from-env <ENV_VAR>` 接受凭据，同时传入两者或两者均不传都会返回 `INVALID_ARGS`。

### `bs auth set` 接受的最大凭据大小是多少？

凭据载荷上限为 `64 KiB`，且会拒绝空输入或纯空白输入。超出限制会返回 `CREDENTIAL_TOO_LARGE`（`exit_code: 2`），空白输入则会返回 `EMPTY_CREDENTIAL`。

### Beast Search 在使用本地认证文件时如何加密存储？

加密回退存储（`auth.enc`）使用纯 Rust `chacha20poly1305` AEAD 加密算法以及 CSPRNG 生成的密钥与随机数。篡改密文、nonce 或认证标签会立即校验失败，而不会静默返回损坏的密钥。

### 当没有可用的操作系统密钥环后端时会发生什么？

`bs auth set` 会以 `KEYRING_UNAVAILABLE`（退出码 `2`）失败关闭，而不是静默地以明文形式把凭据落盘。在没有可用密钥环服务的无头 Linux 容器或 CI 机器上，除非你显式选择开启，否则不会写入任何文件。

### 如何在无头主机上显式启用本地文件存储？

在 `--stdin` 或 `--from-env` 旁同时传入 `--accept-tos` 与 `--allow-plaintext-auth-file`。Beast Search 会将文件权限限制为仅当前用户可访问（尽力而为的 POSIX `0600` 或 Windows `icacls` SID ACL），并在 `set` 和 `status` 时输出醒目的明文存储警告。

### 密钥在内存和调试日志中如何得到保护？

凭据使用附带 `zeroize` 析构清零的 `SecretString` 包裹，离开作用域时即刻覆写内存。Rust `1.101` 脱敏 `Debug` 辅助方法会将密钥渲染为 `[REDACTED]` 并省略 `serde::Serialize`，确保令牌绝不会泄露进 `{:?}` 日志或 JSON 转储中。

### `bs auth status` 会针对已配置平台显示哪些信息？

`bs auth status` 会报告平台是否已配置、当前激活的 `storage_mode` 以及截取的 16 位小写十六进制 `account_hash`（域隔离）。它绝不会打印、回显或还原底层 Cookie 或令牌。

### `bs auth verify` 检查什么？

`bs auth verify <platform>` 会读取存储的元数据与后端记录，确认凭据可以被解密或读取且其完整性与 `account_hash` 匹配。如果验证失败，它会以 `AUTH_VERIFICATION_FAILED`（`exit_code: 1`）退出。

### `bs auth remove` 如何擦除已存储的凭据？

`bs auth remove <platform>` 会删除元数据条目、清除激活时的系统密钥环槽位，并在解除链接任何本地凭据文件前执行尽力而为的零值覆写（最多 `1 MiB`）。这降低了过期密钥残留在缓存目录中的风险。

### `bs auth` 是否暴露网络 API 或 MCP action？

不会。`bs_run` 是只读的，绝不会接受、存储、列出或返回来自 `bs auth` 的原始凭据。凭据管理严格保留在本地 CLI 上，确保 AI Agent 无法要求服务器外泄令牌。

### `bs` 如何校验下载的 `static-embed` 运行时资产？

运行时资产会下载至 `<models_dir>/<asset>/<sha256>/<filename>`，并在原子切换 `current.json` 指针前对照其固定的 SHA-256 摘要校验。分离清单签名使用纯 Rust `ed25519-dalek`（当缺少必填签名或签名无效时严格失败关闭）。

### 如果 `static-embed` 清单签名畸形或不受信任会发生什么？

`FailClosedVerifier` 会在任何文件被激活前拒绝缺失、截断、畸形或不受信任的 `ed25519-dalek` 签名。现有的已验证资产保持完好无损，错误信息会在运行 `bs status --json` 时的 `last_error` 字段中呈现。

### 我可以审计 `static-embed` 下载的确切 URL 与 SHA-256 吗？

可以。[`SECURITY.md`](../../SECURITY.md) 列出了 `model.safetensors`（`30,236,760` 字节，SHA-256 `f65d0f325faadc1e121c319e2faa41170d3fa07d8c89abd48ca5358d9a223de2`）和 `vocab.txt`（`219,690` 字节）的确切公开免认证 URL 与字节大小。两个文件均无需登录或账号令牌。

### `bs visas` 如何保护用户免受仿冒签证门户侵害？

`bs visas` 与 `bs academia visa` 将门户记录严格限制为经核验的官方政府域名，并剔除了容易静默过时的硬编码费用表。用户始终通过链接直达权威使领馆或移民局站点。

### `bs safety` 的输出是否构成医疗、法律或金融建议？

不构成。每份 `SafetyReport` 和 Markdown 输出都附带 `SAFETY_DISCLAIMER`，声明记录直接来源于公开政府与开放数据源（`openFDA`、`CPSC`、`NHTSA`、`CFPB`、`DailyMed`、`Open Food Facts` 及全球监管机构）。重要决策前请务必向官方机构或持牌专业人士核实。

### Beast Search 在审计仓库时是否包含密钥扫描保护？

包含。本地仓库检查与安全规则能够识别常见凭据模式（`ghp_`、`github_pat_`、云密钥、Bearer 令牌），并在输出摘要前脱敏敏感值。配合专用 CI 密钥扫描器使用可实现完整的组织级覆盖。

### Beast Search 如何避免遗留临时文件或半途下载文件？

下载会流式写入受 `.fetch.lock` 文件保护的同级临时文件，仅在大小与 SHA-256 核验通过后才通过原子重命名晋升生效。中断的传输会被安全清理，不会损坏上一个已知良好的产物。

### `v0.5.0` 的 `cargo-audit` 和 `cargo-deny` 状态如何？

`v0.5.0` 依赖图以 `0` 个已知漏洞通过 `cargo-audit`，并在 `AGPL-3.0-only` 许可证策略下以退出码 `0` 通过 `cargo deny check`。纯 Rust crate（`ruzstd`、`ed25519-dalek`、`chacha20poly1305`、`jaq-core`、`quick-xml`、`serde-sarif`）使工作区保持零新增强制 C FFI。

### `deny.toml` 中是否记录了任何既有的 C FFI 传递依赖？

是的。`deny.toml` 记录了三条既有的传递 `zstd-sys` 链路（`wreq`/`wreq-util`、`tower-http -> async-compression -> compression-codecs` 以及 `tantivy-sstable`）。Beast Search 在 `v0.5.0` 中新增了零个强制 C FFI 根依赖，且依赖图中不存在 `openssl-sys`。

### Beast Search 工作区代码是否以零 unsafe 块通过 `cargo geiger`？

全部 14 个工作区 crate 与 `bs-cli/src/main.rs` 均强制开启 `#![forbid(unsafe_code)]`，在第一方代码中实现 `0` 个 `unsafe {` 块。该保证在每个发布门禁上都会与 `clippy -- -D warnings` 一并接受自动检查。

### 应该如何向 Beast Search 报告安全漏洞？

请勿提交公开的 GitHub Issue。请按照 [`SECURITY.md`](../../SECURITY.md) 的说明通过 GitHub Security Advisories 提交私密报告，并附上受影响的 crate 或参数、最小复现步骤、`bs --version` 与操作系统信息。

## 6. `local_runtime`、离线运行与性能

### Beast Search `v0.5.0` 中的 `local_runtime` 是什么？

`local_runtime` 是 `bs-core` 中的纯安全 Rust 子系统，负责有界的设备端语义索引（`static-embed`）、确定性结构化提取回退、经校验的资产缓存与只读状态报告。它以明确的资源上限与诚实的就绪状态报告取代了已弃用的孤立 `local_ai` 设计。

### `static-embed` 与 `compact-extract` 之间的 `W05` 诚实分工是什么？

在 `W05` 实证评估中，`static-embed` 通过了实用性与占用目标，并作为可选设备端语义索引资产发布（磁盘缓存约 `29 MiB`，内存压缩约 `3.7 MiB`）。神经提取版 `compact-extract` 获得了诚实的 `NO-GO` 评估结论（`compact_extract_ready: false`），因此结构化提取采用高速纯 Rust 确定性解析器，零神经提取模型下载。

### 为什么 `v0.5.0` 中 `compact_extract_ready` 始终为 `false`？

该字段保留在 `schema/runtime_assets_status_v050.json` 中用于保持 schema 兼容，并诚实报告 `false`（`disabled_no_go_deterministic_fallback`），因为不随版本分发或下载任何神经提取权重。`bs` 不会提供脆弱或具有误导性的占位存根，而是直接运行确定性 `JSON-LD`、hydration、表格、DOM 密度和文档解析器。

### 与加载模型相比，确定性提取回退有多快？

确定性提取在典型页面上耗时不足 `1 ms`，零模型下载、零预热延迟、零 GPU 需求。它可在不可信数据边界框架内提取标题、最多 `8` 条关键事实、最多 `8` 条数字行以及最多 `16` 个去重 HTTP(S) URL。

### `static-embed` 在磁盘和内存上各占多大？

固定的 `model.safetensors`（`30,236,760` 字节 / `28.84 MiB`）和 `vocab.txt`（`219,690` 字节 / `214.5 KiB`）在系统缓存目录中约占 `29 MiB` 磁盘空间。运行时，Beast Search 会将语义表压缩至约 `3.7 MiB` 内存（`EMBED_DIM = 256`，每条记录 `130` 字节配半精度缩放因子）。

### `static-embed` 在嵌入或索引期间是否会发起任何云端 API 调用？

不会。一旦完成本地下载与 SHA-256 校验（或离线回退），每次嵌入查询与余弦相似度计算都完全在纯安全 Rust 中于本地设备执行。没有任何文档文本或查询词会为了生成嵌入而离开你的机器。

### 如果 `static-embed` 资产尚未下载会发生什么？

Beast Search 会优雅地降级到内置的确定性回退嵌入表（`DEFAULT_FALLBACK_VOCAB = 4096`）。搜索、提取与本地索引将继续离线正常工作，不会崩溃或阻塞在网络请求上。

### 哪些硬性执行上限保护 `local_runtime` 免受失控使用？

`local_runtime` 强制实施三个编译期常量：`MAX_CONTEXT_TOKENS = 2048`、`INFERENCE_TIMEOUT_MS = 5000`（`5 s` 墙钟超时）以及通过进程级信号量实现的 `MAX_CONCURRENT_INFERENCES = 2`。超出这些限制会返回显式的类型化 `LocalRuntimeError` 变体，而不会卡死或耗尽内存。

### 如何解析运行时资产所在的缓存目录？

各平台的解析优先级完全统一：先看 `$BS_CACHE_DIR/models`，其次 `$XDG_CACHE_HOME/beast-search/models`，随后 Windows 使用 `%LOCALAPPDATA%\beast-search\models`，macOS 使用 `~/Library/Caches/beast-search/models`，Linux 使用 `~/.cache/beast-search/models`。运行 `bs status --json` 会打印解析出的确切 `cache_dir` 且不创建任何目录。

### `bs status --json` 在只读环境中运行安全吗？

安全。`bs status --json` 对解析出的缓存目录仅执行严格只读探测，不创建或修改任何文件。它返回符合 `schema/runtime_assets_status_v050.json` 的全部 7 个字段：`ready`、`version`、`bytes`、`cache_dir`、`compact_extract_ready`、`static_embed_ready` 与 `last_error`。

### 哪些条件会禁用 `static-embed` 资产自动下载？

只要传入 `--no-fetch-runtime` 或 `--offline`，或者设置了 `BS_OFFLINE=1` 或真值 `CI` 环境变量（如 `CI=1` 或 `CI=true`），自动下载就会跳过。在 `--quiet`、`--json`、`CI` 或非 TTY stderr 下，下载进度提示也会自动抑制，确保结构化 stdout 保持干净。

### `bs` 在完全物理隔离或离线网络下如何表现？

启用 `--offline` 或 `BS_OFFLINE=1` 后，Beast Search 不会发起任何针对运行时资产或在线搜索 API 的远程请求。你仍可运行 `bs status --json`、`bs local` 全文/正则/EXIF/trigram 搜索、`bs git` 仓库分析、本地输入的 `bs extract` 以及查询 `10` 个内置 Tier-A 数据包（`636,640 B`）。

### 什么是 `10` 个内置 Tier-A 数据包？为什么它们如此小巧？

Tier-A 数据包搭载精选开放数据目录（严格为 `CC0-1.0` 或 `Unlicense`），使用纯 Rust `ruzstd` 压缩并直接纳入仓库与构建流水线。全部 `10` 个数据包压缩后的总体积仅为 `636,640 B`：仅占 `15,728,640 B`（`15 MiB`）硬预算上限的 `4.05%`。

### 两个 `bs` 进程能否安全共享同一个运行时资产缓存？

可以。资产下载在流式写入临时暂存路径前会先获取同级 `.fetch.lock` 文件锁，校验 SHA-256 摘要，再通过带重试的原子重命名更新 `current.json`。并发调用方要么短暂等待，要么读取上一个已验证的 `current.json` 快照，不会看到写入一半的文件。

### `static-embed` 需要 GPU、CUDA、ROCm 或 NPU 吗？

不需要。`static-embed` 使用纯 Rust CPU 算术（`EMBED_DIM = 256`），无需 GPU 驱动、CUDA 工具包或动态原生 ML 运行时。它在笔记本电脑、极简容器、CI 运行器和开发工作站上运行表现完全一致。

### `DEFAULT_ASSET_MAX_BYTES` 与 `DEFAULT_MANIFEST_MAX_BYTES` 有什么区别？

`DEFAULT_ASSET_MAX_BYTES` 将单个下载的运行时资产大对象限制在 `64 MiB`，而 `DEFAULT_MANIFEST_MAX_BYTES` 将 JSON 清单元数据限制在 `256 KiB`。这两个限制共同防止错误配置或恶意端点耗尽磁盘空间。

### 记录在案的 `bs` `v0.5.0` 发布二进制体积是多少？

在 PGO 前的 `benchmarks/v0.5.0.json` 快照中，`target/release/bs.exe` 体积为 `30.98 MiB`（`32,488,960` 字节），构建参数为 `opt-level = 3`、`lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = "symbols"` 与 `trim-paths = "object"`。最终 LLVM PGO `v0.5.0` 发布快照会在 [`BENCHMARKS.md`](../../BENCHMARKS.md) 中直接刷新该数字。

### `bs --version` 和 `bs status --json` 的冷启动速度有多快？

在记录的 PGO 前 Windows 11 快照（`n = 15`）中，`bs --version` 中位数为 `33.57 ms`（`MAD 2.52 ms`，均值 `38.46 ms`，p95 `57.19 ms`），`bs status --json` 中位数为 `33.76 ms`（`MAD 1.75 ms`，均值 `34.59 ms`，p95 `40.17 ms`）。因为 `bs` 是单个原生 Rust 二进制文件，没有任何解释器启动惩罚。

### MCP `bs_run` 的延迟和 RSS 内存占用是多少？

在记录快照的 `200` 次离线 `bs_run` 调用（`MCP 2025-11-25`）中，`bs_run` 实现了 `0.19 ms` `p50` 与 `0.27 ms` `p95`，`0` 错误。峰值 RSS 仅从初始化后的 `10.86 MiB`、`tools/list` 后的 `11.05 MiB` 微增至 `11.83 MiB`（峰值 `12,402,688` 字节）。

### Beast Search 在持续的 MCP 会话中是否存在内存泄漏？

在记录的 `1,000` 次请求 RSS 浸泡测试中，内存稳定在 `18.59 MiB`，全程漂移 `-1.14%`，远低于 `< 5%` 的漂移门禁。有界缓存、超大响应溢出文件与严格的并发上限有效防止了无界堆增长。

### Rust `1.101.0` 的 `#[optimize(size)]` 和 `#[optimize(speed)]` 如何提升性能？

热路径的解析、URL 归一化、BM25F/RRF/SimHash 排序与本地搜索循环标注了 `#[optimize(speed)]` 以优先优化吞吐量。冷路径的 CLI 帮助界面、静态目录与 TUI 格式化辅助函数则使用 `#[optimize(size)]`，避免冷代码膨胀指令缓存或二进制体积。

### LLVM PGO 与 fat LTO 在 `v0.5.0` 发布构建中扮演什么角色？

生产发布构建将 `[profile.release]`（`lto = "fat"`、`codegen-units = 1`、`panic = "abort"`、`strip = "symbols"`、`trim-paths = "object"`）与基于配置文件的优化（`-Cprofile-generate` → 代表性工作负载 → `llvm-profdata merge` → `-Cprofile-use`）相结合。PGO 无需新增任何运行时依赖，即可改善热路径提取、排序和 MCP 分发的分支布局。

### 为什么 `Cargo.toml` 中有独立的 `[profile.ci-release]` 配置？

`[profile.ci-release]` 继承自 `[profile.release]`，但将配置切换为 `lto = "thin"` 与 `codegen-units = 16`。这加快了 PR 与 CI 的构建速度，同时将完整的 fat-LTO 单代码生成单元构建保留给最终发布二进制。

### `bs local` 如何在大型代码库和笔记库上保持高速？

`bs local` 通过 `grep-searcher` 与 `grep-regex` 流式匹配，并结合可选的 trigram 倒排加速与严格过滤参数（`--ext`、`--min-size`、`--max-size`、`--mime`）。由于 `bs-local` 不引入沉重的 HTTP/BoringSSL 依赖，本地搜索始终保持轻量且响应迅速。

### `bs_run` 如何降低空闲 MCP Token 成本？

仅暴露单个 `bs_run` 工具而不是数十个独立的 MCP 工具 schema，使宿主在每一轮对话中的初始提示词开销都保持极小。搭配 `text_only: true`、`budget_tokens` 与紧凑溢出摘要，Agent 即可运行多步研究 DAG 而不会撑爆上下文预算。

### 当响应超出配置的输出或 Token 预算时会发生什么？

Beast Search 不会在结构中间盲目截断，也不会向 Agent 上下文倾倒数 MB 内容。它会按排序打包高价值结果以适配 `budget_tokens`，并将超大载荷写入隔离的溢出文件，同时附上清晰的截断提示和后续路径。

### `bs` 是否对扫描版 PDF 执行 OCR 或视觉推理？

不执行。`v0.5.0` 不随版本提供 OCR 或视觉模型。当 `pdf_oxide` 遇到 PDF 页面时，`bs` 会诚实地检测页面是扫描版还是包含文本层，方便调用方判断是直接提取嵌入文本还是交由其他工具处理。

### Beast Search 如何避免每次抓取都启动无头浏览器？

绝大多数现代文档、博客、论文与 API 都直接通过 HTTP 返回可用的 HTML、JSON-LD、hydration 数据块或 RSS。通过结合 `wreq` TLS 指纹模拟、`dom_smoothie`/CETD 提取与沙箱化 QuickJS-NG 挑战求解器，`bs` 省去了常规读取时 Chromium 进程动辄数百 MB 的内存与启动成本。

### 什么时候应该清理或迁移 `BS_CACHE_DIR`？

当你希望 CI 运行器、容器或多用户宿主跨调用共享持久化缓存卷时，请设置 `BS_CACHE_DIR`。若需回收磁盘空间，停止运行中的 `bs` 进程并删除 `models/` 子目录即可；`bs` 会干净地回退到离线模式，或在下次在线运行时重新获取经校验的资产。

### `bs status --json` 会在每次调用时校验 `static-embed` 的每一个字节吗？

不会。`bs status --json` 旨在快速（中位数约 `33.76 ms`）且只读，因此它仅执行深度有界（`STATUS_SCAN_MAX_DEPTH = 4`）的目录元数据扫描并检查 `current.json` 清单的可读性。完整的 SHA-256 校验会在下载/晋升阶段以及激活新资产目录前完成。

## 7. 同类对比与替代方案

<!-- sanitize:comparison-start -->

### 在 AI Agent 搜索场景下，Beast Search 与 Tavily 相比如何？

Tavily 是一款托管式商业搜索 API，需要注册 API 密钥、管理月度配额，并将每条查询发送到第三方 SaaS 端点。Beast Search 则作为单个零密钥 Rust 二进制文件在本地运行，涵盖网页搜索、提取、文档、论文、OSINT、本地文件以及 53 个 MCP action，零按次计费。如果你需要零本地二进制占用的完全托管云端端点，请选择 Tavily；如果你看重零密钥隐私保护、离线本地搜索与确定性结构化提取，请选择 `bs`。

### 在语义网页搜索方面，Beast Search 与 Exa 相比如何？

Exa 专注于在专有云端网页索引上提供托管神经嵌入与相似性搜索，按 API 调用计费。Beast Search 将多引擎公开网页搜索与本地 `static-embed` 语义索引、BM25F/RRF 排序以及深度垂直领域（论文、专利、法律、招聘、消费者安全）结合在一起，无需 API 密钥。当你明确需要 Exa 的专有托管爬取索引时可以配合使用；日常工作请将 `bs` 作为主力零密钥工具。

### Beast Search 与 Brave Search API 相比如何？

Brave Search API 提供独立的托管搜索索引及免费额度，但仍需注册账号并管理 API 密钥。Beast Search 开箱即用、零注册、零密钥轮换，并在单个二进制中额外整合了提取、爬取、RSS、Git 分析、包查询与本地搜索。

### Beast Search 与 Serper 或 SerpAPI 相比如何？

Serper 与 SerpAPI 通过付费点数套餐将商业搜索引擎结果代理为 JSON。Beast Search 无需任何点数或 API 密钥，并将搜索结果与完整页面提取、`JSON-LD` 解析、PDF 文本提取及 32 步 `batch` DAG 编排统一进单次 `bs_run` MCP 调用。

### Beast Search 与 Perplexity API 相比如何？

Perplexity API 出售在云端生成的托管 LLM 综合答案，不仅产生 Token 费用，还将检索绑定至特定模型供应商。Beast Search 刻意返回原始、有据、带引用、经不可信边界包裹的证据，由*你自己*的 Agent 或 LLM 完成综合推理，零双重计费、零供应商锁定。

### 在网页抓取与 Markdown 提取方面，Beast Search 与 Firecrawl 相比如何？

Firecrawl 是一个托管/可自托管的爬取平台，托管使用时依赖云端基础设施或无头浏览器集群及 API 密钥。Beast Search 是单个轻量级 Rust 二进制文件（约 `31 MiB`，`#![forbid(unsafe_code)]`），内置 SSRF/DNS 绑定、`dom_smoothie` 修剪、`pdf_oxide` PDF 提取与 QuickJS-NG 挑战处理：无需 Docker 栈或 Chromium 集群。对于确实需要完整浏览器交互的重型 JavaScript 单页应用，请将 `bs` 与专用浏览器工具配合使用。

### Beast Search 与 Jina Reader 相比如何？

Jina Reader 通过托管 HTTP 代理端点（`r.jina.ai`）将 URL 转为 Markdown，这意味着外部服务器能看到你抓取的每个 URL，且无付费密钥时会受限流制约。Beast Search 直接从本机提取 Markdown、表格、脚注、hydration JSON 与 PDF，配合 SSRF 绑定、本地缓存，零外部代理日志记录。

### Beast Search 与 Crawl4AI 相比如何？

Crawl4AI 是围绕 Playwright/Chromium 构建的 Python 框架，面向重型动态浏览器爬取与 LLM 辅助提取钩子。Beast Search 主打即刻可用的 CLI/MCP 体验：零 Python 环境、零 Chromium 安装、约 `34 ms` 冷启动与约 `12 MiB` MCP 峰值 RSS。当你已在维护针对复杂交互式 DOM 流程的 Playwright 流水线时，请继续使用 Crawl4AI。

### Beast Search 与 Scrapy 相比如何？

Scrapy 是成熟的 Python 爬虫框架，用于编写自定义、长期运行、面向特定项目的 Twisted 流水线爬虫。Beast Search 则是开箱即用的 Agent 工具与 CLI，常见的搜索、爬取、站点地图、RSS、提取和垂直领域研究任务均可通过一条命令或 MCP action 即刻完成。

### Beast Search 与 SearXNG 相比如何？

SearXNG 是带 Web UI 的自托管 Python 元搜索引擎，通常运行在 Docker 中并可选配 Redis 缓存。Beast Search 让你直接从单个二进制文件获得零密钥多引擎搜索，无需管理 Docker 容器、YAML 引擎配置或本地 Web 服务：同时还额外附带 `bs extract`、`bs local`、`bs git`、`bs research` 与 `bs_run` MCP。

### Beast Search 与仅封装 DuckDuckGo 的 MCP 服务器相比如何？

单一 DuckDuckGo 引擎的 MCP 包装器在触发限流时就会失效，而且不提供提取、PDF 解析、本地搜索或垂直领域能力。Beast Search 在单个只读 `bs_run` 工具内聚合了多个零密钥引擎，配备 RRF 去重、熔断器、回退路由以及 53 个规范 action。

### Beast Search 与 Playwright MCP 或 Puppeteer MCP 相比如何？

Playwright MCP 与 Puppeteer MCP 会启动完整的浏览器实例用于点击、填表、截图与有状态 UI 测试，每个会话消耗数百 MB 内存。在阅读、搜索、提取与研究内容方面，Beast Search 在速度与轻量程度上高出数个数量级。请仅在确实需要交互式点击、登录或视觉截图时使用浏览器 MCP；其余场景搭配 `bs` 效果最佳。

### 在库文档查询方面，Beast Search 与 Context7 相比如何？

Context7 专注于通过 API/MCP 服务器提供托管、预索引的库文档片段。Beast Search 的 `bs docs` 直接零强制密钥抓取最新官方文档、包注册表、Markdown `llms.txt` 规范与仓库元数据，让文档查询保持本地化并跨生态实时更新。

### 在本地搜索方面，Beast Search 与 ripgrep（`rg`）相比如何？

`rg` 是超快终端正则搜索的行业标杆，而 Beast Search 的本地文本/正则搜索实际上正是基于相同的 `grep-searcher` 与 `grep-regex` Rust crate 构建的。`bs local` 在此基础上增加了对 Agent 友好的 JSON 输出、元数据过滤器（`--ext`、`--min-size`、`--max-size`、`--mime`）、EXIF/XMP/ICC `--props`、离线卷快照以及 `allow_local_roots` 失败关闭 MCP 门禁。

### Beast Search 与 `fd` 或 `fselect` 相比如何？

`fd` 擅长极速交互式文件名查找，`fselect` 则为文件系统查询带来了类似 SQL 的谓词语法。`bs local` 将结构化文件属性过滤整合进了同一套统一的 CLI 与 `bs_run` MCP 接口，与内容搜索、trigram 查找及文档提取并肩协作。

### 在 JSON 切片方面，Beast Search 与 `jq` 相比如何？

`jq` 是无处不在的 C 语言命令行 JSON 处理工具。Beast Search 在 `bs extract` 内部直接嵌入了纯 Rust `jaq-core`/`jaq-std`/`jaq-json` 及严格的 AST 白名单沙箱，使结构化过滤在各平台上表现一致，无需调用外部二进制文件，也无死循环风险。

### Beast Search 与 `curl` + `html2text` 相比如何？

将 `curl` 管道输出给 `html2text` 缺乏 SSRF/DNS 绑定、TLS 指纹配置、重定向重校验、解压上限、QuickJS-NG 挑战处理、`JSON-LD`/hydration 提取以及提示注入边界包裹。Beast Search 将所有这些防护与解析器整合进一条确定性命令之中。

### 在 YouTube 方面，Beast Search 与 `yt-dlp` 相比如何？

`yt-dlp` 是基于 Python 与 ffmpeg 下载音视频流、支持数百个媒体站点的强大工具。Beast Search 严格聚焦于轻量级、零密钥的元数据、搜索以及字幕/文字稿获取，非常适合高速 Agent 研究且无需下载数 GB 的视频文件。

### 在 GitHub 研究方面，Beast Search 与 `gh` CLI 相比如何？

GitHub 官方的 `gh` CLI 在需要认证的仓库工作流（如创建 PR、评审 diff、合并与管理发布）中不可或缺。Beast Search 则严格为只读（`bs git`、`bs dev`），专注免认证发现、本地 Git 分析（`--since`/`--author`/`--path`）、仓库 wiki/图表以及跨生态包对比。请保留 `gh` 处理变更操作；用 `bs` 执行只读研究。

### 在安全与 SBOM 检查方面，Beast Search 与 Trivy 相比如何？

Trivy 是面向完整 DevSecOps CI 流水线的综合 Go 漏洞、容器镜像、IaC 与 SBOM 扫描器。Beast Search 的 `bs osint` 与 `bs pkg` 借鉴了只读 CycloneDX/SPDX 与公告查询模式，为开发者和 Agent 提供快速上下文，而非声称替代 Trivy 等专业容器或 IaC 扫描器。

### Beast Search 与 `detect-secrets` 或 `gitleaks` 相比如何？

像 `detect-secrets` 与 `gitleaks` 这样的专业密钥扫描器仍应作为阻止泄露凭据的权威提交前与 CI 门禁。Beast Search 内置了轻量级密钥/IOC 模式检查，用于在 Agent 输出中提供只读审计与脱敏卫生保护。

### Beast Search 与 Scopus 或 Web of Science 等付费学术数据库相比如何？

Scopus 与 Web of Science 需要昂贵的机构订阅。Beast Search 的 `bs papers` 与 `bs academia` 零 API 密钥查询开放学术 API（`OpenAlex`、`Semantic Scholar`、`Crossref`、`arXiv` 等），将引用、DOI、摘要与开放获取链接直接交付给任何研究人员或 Agent。

### Beast Search 与付费专利数据库相比如何？

商业专利平台在高昂年费背后提供深度法律工作流分析。Beast Search 提供零密钥公开专利搜索与检索，适合快速现有技术发现与技术文献筛选，是对正式专利律师工具的有力补充。

### Beast Search 与 Ahrefs 或 Semrush 等商业 SEO 套件相比如何？

Ahrefs 与 Semrush 以企业级定价维护庞大的专有反向链接图谱和历史排名跟踪器。Beast Search 的 `bs audit` 专注于直接针对实时页面执行高速、本地的技术型站内 SEO/AEO/GEO、Schema.org、无障碍与响应头检查，零订阅费用。

### Beast Search 与 Apollo 或 ZoomInfo 等商业 B2B 拓客工具相比如何？

Apollo 与 ZoomInfo 出售富含专有电话/邮箱记录的订阅制联系人数据库。Beast Search 的 `bs prospects` 与 `bs startups` 完全依赖公开网络信号、开放注册表与官方订阅源，零隐蔽数据交易。

### Beast Search 与付费招聘聚合器相比如何？

付费招聘 API 按席位或按千条岗位收费，且往往滞后于公司官网招聘页。Beast Search 的 `bs jobs` 直接使用精选代号目录读取公开 ATS 端点与 RSS 源，提供新鲜岗位且零 API 成本。

### Beast Search 与 OpenAI 内置网页搜索工具相比如何？

OpenAI 内置网页搜索仅在 OpenAI 托管 API 内部运行，按次产生工具费用，且不提供本地文件搜索、Git 检查或垂直领域 API。Beast Search 可跨 12+ 种 IDE 与 Agent 宿主运行，将本地搜索与提取保留在设备端，并支持你选择的任意模型供应商。

### Beast Search 与 Anthropic 原生网页抓取/搜索相比如何？

Anthropic 的托管搜索与抓取工具紧密耦合于 Claude API 会话并在 Anthropic 服务器上运行。Beast Search 通过标准 MCP（`bs_run`）接入 Claude Code、Cursor、Codex、Gemini CLI、OpenCode、Windsurf 等宿主，提供统一的 53 action 覆盖、SSRF 绑定与离线能力。

### Beast Search 与 Gemini Google Search 接地搜索相比如何？

Gemini 接地搜索将检索紧密绑定于 Google 云端端点与计费层级。Beast Search 为你提供厂商中立、零密钥的搜索、提取与研究能力，在任意 IDE、CLI 或 CI 运行器上产出可复现的 JSON/Markdown 产物。

### Beast Search 与 Mistral 或 DeepSeek 网页插件相比如何？

特定供应商的插件会将你的工具层锁定在单一厂商生态内，且极少覆盖本地文件系统搜索、`bs papers`、`bs jobs`、`bs safety` 或 `batch` DAG 执行。Beast Search 作为可移植的研究底座，适用于你今天运行的任意本地或云端模型。

### Beast Search 与 Qwen、Cohere 或 Voyage 嵌入 API 相比如何？

Cohere 或 Voyage 等云端嵌入 API 按 Token 收费，并需要将私密笔记或代码通过互联网发送出去。Beast Search 可选的 `static-embed` 资产完全在本地设备运行，内存仅约 `3.7 MiB`，零按 Token 费用并支持即时离线回退。

### Beast Search 与 Ollama 或 llama.cpp 相比如何？

Ollama 与 llama.cpp 用于运行对话与补全的完整生成式语言模型，通常需要数 GB 内存或显存。Beast Search 并不试图替代你的生成式 LLM；它是轻量的检索、提取与工具层（约 `31 MiB` 二进制、约 `12 MiB` MCP RSS），负责将整洁、带引用的上下文喂给 Ollama、llama.cpp 或任意云端模型。

### Beast Search 与暴露 50+ 独立工具的多工具 MCP 套件相比如何？

暴露 50+ 个独立 MCP 工具会在每一轮对话中注入数千个 schema Token，拉高延迟并干扰工具选择。Beast Search 仅暴露恰好 `1` 个 MCP 工具（`bs_run`）来路由 `53` 个规范只读 action，在将空闲提示开销降至最低的同时完整保留 OpenAI `strict: true` schema 兼容性。

### Beast Search 与 Readability.js 或 Trafilatura 相比如何？

Readability.js 依赖 Node.js，Trafilatura 依赖 Python，两者主要专注于文章 HTML 清理。Beast Search 将 `dom_smoothie`、CETD 文本密度修剪、表格/脚注保留、`JSON-LD` 解析以及 `pdf_oxide` 编译进单个无依赖原生 Rust 二进制文件。

### Beast Search 与 `pdfplumber` 或 `pypdf` 相比如何？

Python PDF 工具在数据科学 Notebook 中非常实用，但需要 Python 运行时与额外的原生 wheel 包。Beast Search 直接将纯 Rust `pdf_oxide`（默认 `icc-qcms`，零 C FFI `icc-lcms2`）嵌入 `bs extract`，在同一工具流水线中返回 Markdown 与扫描版/文本版诊断信息。

### Beast Search 与 `feedparser`（Python）相比如何？

`feedparser` 是经典的 Python RSS/Atom 解析库。Beast Search 使用纯 Rust `feed-rs` 搭配加固后的 `quick-xml`（拒绝 `DocType` 与深层嵌套），让订阅源摄取在单个静态二进制文件内安全运行。

### Beast Search 与 `whois` / `dig` / `nmap` 相比如何？

`nmap` 是用于授权基础设施测试的主动网络端口扫描器。Beast Search 则严格保持被动与只读（`bs osint` DNS/RDAP/CT/被动检查，零主动扫描或漏洞利用），适合日常研究与域名核验。

### Beast Search 与食品标签评分应用 Yuka 相比如何？

Yuka 是一款主打条形码扫描的移动端消费应用。Beast Search 的 `bs safety --category food-score` 直接在你的终端或 Agent 工作流中暴露来自 Open Food Facts 的透明、可脚本化、零密钥 `0–100` 评分与完整 `FoodScoreBreakdown`。

### Beast Search 与直接使用 Chrome 或 `obscura` 等无头浏览器相比如何？

无头浏览器擅长执行任意现代 SPA、校验移动端/桌面端响应式布局以及截取视觉屏幕截图。Beast Search 则擅长高速 HTTP/API 检索、垂直结构化数据、本地搜索与 32 步研究 DAG。最佳实践是用 `bs` 处理 90% 的阅读/研究任务，仅在必须进行视觉渲染或交互式 DOM 操作时升级至无头浏览器。

### Beast Search 与自建 Python MCP 包装器相比如何？

自定义 Python 脚本需要管理虚拟环境、容易因缺失 wheel 崩溃、缺乏 `#![forbid(unsafe_code)]`，而且极少实现 SSRF DNS 绑定、`allow_local_roots` 污点拦截或 QuickJS-NG 沙箱。Beast Search 开箱即提供这些安全边界、53 个类型化 action 以及 4 种 SDK。

### Beast Search 与 `lynx` 或 `w3m` 相比如何？

`lynx` 与 `w3m` 是供人工阅读网页的交互式终端浏览器。Beast Search 专为结构化、机器可读的 Agent 流水线打造，提供 JSON schema、`budget_tokens` 打包、`batch` DAG 执行以及可直接引用的 Markdown。

### Beast Search 与 `wget` 镜像相比如何？

`wget` 仅镜像原始 HTML 目录树，不包含语义修剪、重复检测、Token 预算或提示注入边界包裹。Beast Search 的 `bs crawl` 遵守 `robots.txt`、对近重复页面去重、修剪样板噪音，并输出适合 LLM 消费的整洁紧凑 Markdown。

### Beast Search 与 `git log` / `git grep` 相比如何？

`git log` 与 `git grep` 是执行精确 Git 操作不可或缺的原生命令。Beast Search 的 `bs git` 在其上补充了结构化贡献者/变更热点摘要（`--since`/`--author`/`--path`）、实体级骨架 diff、wiki/图表辅助以及受白名单门禁保护的 `bs_run` MCP 暴露。

### Beast Search 与 Feedly Pro 等付费 RSS/新闻聚合器相比如何？

Feedly Pro 在按月订阅后提供精美的云端阅读应用与团队订阅源。Beast Search 通过 `feed-rs` 与 OPML 数据包在本地运行零密钥 RSS/Atom 监控、`bs watch` 差异规则与 `bs news` 精选，无需任何账号。

### 什么时候*不*应该单独使用 Beast Search？

当任务需要带认证的写操作（如创建 PR、发送邮件、编辑云文档）、交互式浏览器登录/验证码、视觉 CSS 布局核验、扫描版图像 PDF 的 OCR 识别或主动渗透测试时，请不要单独使用 Beast Search。这些场景请将 `bs` 与专用写入工具、浏览器自动化或专业 DevSecOps 扫描器配合使用。

<!-- sanitize:comparison-end -->

## 8. 4 种 SDK、CI 与测试

### Beast Search `v0.5.0` 提供哪 4 种官方 SDK？

Beast Search 提供四种保持一致封装 `bs` CLI 契约的 SDK：**Rust**（`crates/bs-sdk`）、**Go**（`sdk/go`）、**Python**（`sdk/python`）以及 **TypeScript/Node**（`sdk/ts`）。四者均提供二进制自动解析、强类型命令构建器、结构化错误解码以及离线友好的测试框架。

### 各 SDK 中的二进制解析优先级是如何工作的？

Rust `bs-sdk` 的 `resolve_binary` 辅助函数会依次检查：（1）显式传递给客户端的路径，（2）`BS_BIN` 环境变量，（3）`PATH` 中的目录，以及（4）默认操作系统缓存目录。如果未找到可执行文件，它会返回列出所有已搜索位置的 `BeastSdkError::BinaryNotFound`。

### 各 SDK 如何处理来自 `bs` 的结构化错误？

所有 SDK 都会从精确 JSON 输出或子进程输出的最后一行 `{...}` 中解析冻结的 `ErrorEnvelope` 模式（`1.0.0`）。调用方直接获得结构化的 `{ error, why, suggestion, example }` 字段，而无需在 stderr 文本上脆弱地使用正则抓取。

### Rust 版 `bs-sdk` 提供哪些生命周期钩子？

`bs-sdk` 定义了 `SdkHook` trait，在三个阶段发出 `HookEvent`（`SCHEMA_VERSION = "1.0.0"`）：`before_call`（可通过 `BeastSdkError::HookAborted` 中止执行）、`after_call`（包含 `elapsed_ms` 与 `exit_code`）以及 `on_error`（包含已解码的 `ErrorEnvelope`）。

### 如何在不发起真实网络调用的情况下对 `bs-sdk` Webhook 进行单元测试？

在单元测试中将 `DryRunTransport` 附加到 `WebhookHook` 即可。它仍会对每个目标 URL 运行 `bs_core::ssrf::validate_url`，并将 `RecordedWebhookPost` 载荷记录在内存中，确保 CI 完全离线且确定。

### `crates/bs-sdk` 能否安全嵌入到开启 `#![forbid(unsafe_code)]` 的 Rust 服务中？

可以。`bs-sdk` 在 crate 根目录强制开启 `#![forbid(unsafe_code)]`，在 Edition 2024 与 MSRV `1.101` 下干净编译，且不会向你的应用 crate 引入任何沉重的抓取或 HTTP 依赖项。

### 构建 Beast Search `v0.5.0` 需要哪个 Rust 工具链与 MSRV？

工作区要求 **MSRV `1.101`**（`rustc 1.101.0`，Edition `2024`）。执行 `rustup update stable` 即可启用 `trim-paths = "object"`、`#[optimize(size/speed)]`、脱敏 `Debug::*_with`、`Vec::try_remove`、字节切片 `split_once` 以及 Windows `CommandExt::inherit_handles`。

### 有多少自动化测试验证了 Beast Search `v0.5.0`？

`v0.5.0` 验证套件通过了 **`5,099` 个 Rust 测试**（另加 **`53` 个文档测试**）与 **`71` 个 Go/Python/TypeScript SDK 测试**，总计 **`5,170`** 项自动化检查，`0` 失败且 `0` 个 `#[ignore]` 忽略测试。

### 这 `71` 个非 Rust SDK 测试是如何分布的？

Go、Python 与 TypeScript SDK 套件共同运行 `71` 个契约、构建器、错误信封与二进制解析测试（分布在 `sdk/go`、`sdk/python` 与 `sdk/ts`）。每个 SDK 测试均在离线状态下确定运行，无需实时 API 密钥。

### 为什么 `proptest` 用例按 1 个测试函数计算而不是 256 个？

每个 `proptest!` 块在 PR CI 中运行 `256` 组随机输入（夜间构建为 `1,000` 组），但 Beast Search 的反注水审计将每个 `proptest!` 函数计为 **1** 个真实测试。这确保了 `5,099` 个 Rust 测试的数量反映的是真实、独立的覆盖率，而不是膨胀的迭代乘数。

### `insta` 黄金快照在 `bs-extract` 中起什么作用？

`insta` 快照锁定了全部 5 个代码围栏扫描器、表格渲染器、脚注提取器以及 `extract --mode structured` 的精确 Markdown 输出。任何关于转义、围栏嵌套或结构化字段的意外偏移都会在 CI 中确定性地失败。

### Beast Search 如何离线测试 HTTP 错误路径与故障注入？

集成测试使用 `wiremock`（`0.6`）在本地回环启动模拟服务器，返回超时、429 限流、畸形 HTML、gzip 炸弹、重定向循环与无效 XML。这可以在 CI 中确定性地验证弹性，而无需请求线上第三方网站。

### `assert_cmd` + `predicates` 为 `bs` CLI 验证什么？

CLI 契约测试端到端执行编译后的 `bs` 二进制文件。它会断言退出码、stdout/stderr 分离、`--json` schema 有效性、`--offline` 静默行为以及跨平台的结构化 `ErrorEnvelope` 字段。

### 仓库中有多少个 `cargo-fuzz` 目标？

`fuzz/` 工作区包含 **`7` 个模糊测试目标**，用于压测不可信解析器、URL 归一化、提取流水线、归档/标记处理器与结构化输入边界。发生变更的 crate 会在安全门禁期间重新运行其对应的 fuzz 目标。

### 为什么 Beast Search 在 CI 和本地验证中使用 `cargo-nextest`？

`cargo-nextest` 在并行调度的隔离进程中执行每个 Rust 测试。这能捕获意外的全局状态耦合、加速 `5,099` 项测试的运行并生成清晰的失败摘要。

### 如何在本地运行完整的 Rust 测试套件？

运行 `cargo nextest run --workspace --all-targets`（或 `cargo test --workspace --no-fail-fast`），随后运行 `cargo test --workspace --doc` 执行 `53` 项文档测试。两者均需要 Rust `1.101.0`+ 且完全离线运行。

### 如何运行 Go、Python 和 TypeScript SDK 测试套件？

分别在 `sdk/go` 中运行 `go test ./...`、在 `sdk/python` 中运行 `pytest`、在 `sdk/ts` 中运行 `npm test`。每个套件都会针对桩可执行文件验证类型化参数生成、`ErrorEnvelope` 解析与二进制解析逻辑。

### 每个 Beast Search CI 门禁会运行哪些静态分析器？

CI 强制执行 `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --all-features -- -D warnings`、`cargo audit`（`0` 个漏洞）以及 `cargo deny check`（针对 `AGPL-3.0-only` 许可证与依赖图规则退出码为 `0`）。

### automated sanitization checks 如何保护公开提交和文档？

`the sanitization check` 会扫描代码、文档、SVG、文件名和清单，检查是否混入密钥令牌、未经验证的数据包所有者、不需要跟踪的文件，以及对比区块之外的外部项目引用。

### `the sanitization allowlist` 控制什么？

它将豁免列表保持为明确、精简且便于审计：列出已批准的 crate 导入令牌、已验证的清单所有者、必需的公开 API 主机名、安全检测测试样本以及对比区块边界。它绝不允许放行未经验证的所有者或原始密钥。

### `the strict pack license check` 如何校验数据包？

它检查 `sources/pack_manifest.toml` 是否使用真实的固定 SHA-256 哈希（不含全零占位值）、已验证的来源所有者、每条记录的 `pin_verified = true`、严格属于 `{CC0-1.0, Unlicense, US-Gov-PD}` 的 Tier-A SPDX 许可证，以及不超过 `15,728,640` 字节（`15 MiB`）的压缩总大小。

### `the 500-entry FAQ validator` 检查什么？

它验证有效 UTF-8（零替换字符或 NUL 字节）、精确的 10 个锁定 `##` 章节标题与配额（`35+55+60+130+55+30+45+35+35+20 = 500`）、唯一的归一化问题主干、充实的回答（排除代码块后 `>= 2` 句或 `>= 120` 字符）、`## 7` 上的对比标记、有效的相对链接以及零过时指标。

### `the internal link validator` 验证什么？

它会解析根目录文档、`docs/`、`i18n/` 与 `FAQ.md` 中的 Markdown 链接，确认每个相对文件路径都指向磁盘上真实存在的文件。这确保了重构或 crate 合并后文档导航依然健康。

### `the pre-release manifest check` 如何守护发布？

它检查版本号、MSRV `1.101`、MCP 元数据（`server.json`）、npm/PyPI 清单与预发布打包模板是否保持同步。同时它绝不会伪造尚未发布的 GitHub 归档 SHA-256 哈希。

### 为什么 `CI=1` 运行保证不会下载 `static-embed` 权重？

自动化 CI 运行器会设置 `CI=1`（或 `CI=true`），Beast Search 将其视为跳过远程 `static-embed` 下载并抑制 stderr 下载提示的自动信号。这使测试保持高速、确定，且不受外部 Hugging Face 可用性波动影响。

### 我可以在 `miri` 下运行 `bs-core` 测试吗？

可以对不链接 `wreq`/BoringSSL 或平台 C TLS 库的纯 Rust crate 与模块运行定向 `miri` 检查。由于全部 14 个工作区 crate 都强制启用 `#![forbid(unsafe_code)]`，`miri` 可作为对任何传递纯 Rust 数据结构的额外验证。

### `cargo deny` 是否同时检查许可证与重复/禁用 crate？

是的。`cargo deny check` 会在完整依赖图上验证 `AGPL-3.0-only` 许可证兼容性、标记已知安全公告、检查重复版本膨胀，并强制执行 `deny.toml` 白名单（确认不存在 `openssl-sys` 且无新增 `zstd-sys` 根依赖）。

### 哪些 GitHub Actions 加速了 CI 中的 Rust 构建？

CI 工作流使用路径过滤器（`dorny/paths-filter`）为纯文档变更走快速通道，使用共享 Cargo 缓存（`Swatinem/rust-cache`）与可选的按操作系统 `sccache` 缓存，并搭配 `[profile.ci-release]`（`lto = "thin"`，`codegen-units = 16`）加速 PR 构建。

### Python 与 TypeScript SDK 包如何配置发布？

`sdk/python/pyproject.toml` 与 `sdk/ts/package.json` 声明了与 Rust CLI 和 `server.json` 对齐的 `v0.5.0` 元数据。两者均精确镜像 CLI 参数名与 `ErrorEnvelope` 模式，且不捆绑重复的平台二进制文件。

### SDK 暴露 `bs_run`/MCP 辅助函数与直接调用 CLI 有何区别？

4 种 SDK 通过类型化参数构建器直接调用本地 `bs` 可执行文件，以获得最低延迟与完整的 CLI 参数一致性。对于支持 MCP 的 AI Agent 宿主，请直接使用 `bs mcp`（stdio 或 HTTP）来暴露 `bs_run`（`53` 个规范 action）。

### 如果 SDK 传入了无效参数或空查询会发生什么？

子进程会以非零状态码退出，并返回结构化 `ErrorEnvelope` JSON 载荷，解释错误码、原因、具体建议与合法示例命令。SDK 会直接将该信封透传给调用方，方便干净恢复。

### Windows 上如何运行完整的验证检查？

CI 和本地 Windows 检查会依次运行代码格式化（`cargo fmt --check`）、Clippy（`-D warnings`）、覆盖整个工作区的 `cargo-nextest`，以及文档和清单校验脚本，并直接记录测试运行器输出的实际测试数量。

### SDK 是否强制支持严格超时或取消？

支持。调用方可以传入进程/上下文取消信号（Go `context.Context`、Python 子进程超时、Node `AbortSignal` 或 Rust 中的自定义 `CommandRunner` 实现）。这能防止挂起的子进程阻塞上游服务。

### 如何验证本地发布二进制匹配 `v0.5.0` 且未泄露宿主路径？

运行 `./target/release/bs.exe --version` 确认输出 `bs 0.5.0`，检查 `./target/release/bs.exe status --json`，并确认编译后的二进制文件中不包含本地绝对主目录路径字符串（由 `trim-paths = "object"` 强制保障）。

### 实证基准测试数据和测试计数记录在哪里？

结构化基准快照存放在 [`benchmarks/v0.5.0.json`](../../benchmarks/v0.5.0.json)，人类可读的汇总存放在 [`BENCHMARKS.md`](../../BENCHMARKS.md)。CI 验证门禁会直接从真实测试运行器输出重新生成测试计数，绝非人工估算。

## 9. 故障排查与错误码

### 为什么对本地文件夹调用 `bs_run` 时会收到 `LOCAL_ROOT_DENIED`？

默认情况下，MCP 服务器中的 `allow_local_roots` 为空数组（`[]`），因此每个本地路径 action（`local`、`git`、`skill_search`、`pkg.manifest`、`colors.from_image`、`design.lint`）都会失败关闭。请在 `config.toml` 中将你要暴露的确切目录加入 `allow_local_roots` 并重启 MCP 服务器。

### 为什么即使在白名单目录内部仍会收到 `SENSITIVE_PATH_DENIED`？

Beast Search 无条件拦截 `.git`、`.ssh`、`.env*`、凭据文件、指向白名单根目录之外的符号链接逃逸以及 NTFS 备用数据流（ADS）。如果你需要 `bs local` 检查非敏感文件，请将它们移出受保护的点目录。

### `bs auth set` 期间导致 `KEYRING_UNAVAILABLE` 的原因是什么？

未检测到激活的操作系统密钥环后端（常见于无头 Linux 容器、无 D-Bus/Secret Service 的 SSH 会话或已锁定的钥匙串）。请解锁/配置你的系统密钥环，或通过传入 `--accept-tos --allow-plaintext-auth-file` 显式启用受限权限的本地文件存储。

### 为什么 `bs auth set` 会以 `TOS_NOT_ACCEPTED` 失败？

因为你省略了 `--accept-tos`。由于可选的非 YouTube 社交认证属于非官方机制并存在平台服务条款风险，`bs auth set` 要求在每次存储凭据时通过 `--accept-tos` 显式确认。

### 如何解决 `bs auth` 报出的 `UNSUPPORTED_PLATFORM`？

`bs auth` 仅接受五个代号：`x`、`instagram`、`linkedin`、`facebook` 与 `tiktok`。YouTube 完全零密钥可用，不需要使用 `bs auth`。

### 为什么 `bs auth set` 返回 `EMPTY_CREDENTIAL` 或 `CREDENTIAL_TOO_LARGE`？

`EMPTY_CREDENTIAL` 表示 stdin 流或环境变量为空或仅含空白字符；`CREDENTIAL_TOO_LARGE` 表示载荷超过了 `64 KiB` 上限。请确认管道或环境变量中仅包含所需的 Cookie/令牌值。

### `bs auth set` 出现 `INVALID_ARGS` 的原因是什么？

你必须**仅**提供 `--stdin` **或** `--from-env <ENV_VAR>` 之一，不能同时提供也不能都不提供。此外，在运行 `bs auth set` 前请确认指定的环境变量已在当前 Shell 会话中导出。

### `AUTH_NOT_CONFIGURED` 和 `AUTH_VERIFICATION_FAILED` 分别意味着什么？

`AUTH_NOT_CONFIGURED`（`exit_code: 1`）表示该平台尚无已存储凭据。`AUTH_VERIFICATION_FAILED`（`exit_code: 1`）表示元数据记录、`account_hash` 或 AEAD 标签校验失败；请运行 `bs auth remove <platform>` 后重新干净添加凭据。

### 为什么某个 URL 会因 SSRF 或非公网 IP 错误失败？

目标 URL 解析到了回环、RFC1918 私有、链路本地、CGNAT、云元数据、唯一本地 IPv6、IPv4 映射 IPv6、NAT64 或 6to4 地址：或者重定向到了此类地址。Beast Search 按设计拦截所有非公网 IP 类别以防范 SSRF。

### 为什么抓取因重定向次数超限而中止？

重定向链上限为 `MAX_REDIRECTS = 5`，且每一跳都会重新接受 SSRF 守卫校验。如果某个链接在追踪/登录循环间反复跳转，请直接传入规范的目标 URL。

### 为什么远程下载会因解压或大小超限错误而失败？

HTTP gzip 解压上限为 `64 MiB`，`bs skill-search` zip 提取上限为 `16 MiB`，`bs colors --from-image` 解压上限为 `32 MiB`，`bs update` 归档上限为 `128 MiB`，`.sha256` 校验文件上限为 `16 KiB`。超大或畸形载荷会被提前中止以保护宿主内存。

### 为什么 `bs extract` 拒绝某个 `jaq` 过滤表达式？

嵌入式 `jaq-core` 沙箱强制执行 AST 白名单，禁用 `while`、`until`、`repeat`、无界递归以及所有 I/O 函数。请改用纯字段选择、管道、数组和有界过滤器重写表达式。

### 为什么某个 RSS 或 XML 订阅源解析失败？

流式 `quick-xml` 会拒绝 `Event::DocType` 声明、XML 实体扩展以及超过 `16` 层的元素嵌套。如果订阅源返回的是 HTML 错误页面或畸形 DTD 包装，请直接使用 `bs fetch` 检查该 URL。

### `bs status --json` 显示 `compact_extract_ready: false` 是什么意思？

这在 `v0.5.0` 中是**预期行为**，并非错误。结构化提取运行的是高速纯 Rust 确定性解析器，零神经提取下载；请查看 `static_embed_ready` 和 `last_error` 以判断 `static-embed` 状态。

### 为什么刚安装完 `bs` 后 `static_embed_ready` 为 `false`？

如果你是离线安装、设置了 `BS_OFFLINE=1`、运行在 `CI=1` 下，或传入了 `--no-fetch-runtime`，`bs` 会按设计跳过下载 `static-embed`。即便 `static_embed_ready: false`，搜索与本地索引仍会通过内置回退表正常工作。

### 如何排查 `bs status --json` 中非空的 `last_error`？

查看 `last_error` 中的消息：它通常表示 `current.json` 清单损坏、`ed25519-dalek` 签名验证失败，或下载中断导致的 SHA-256 不匹配。删除受影响的 `<models_dir>/static-embed/` 目录并在联网环境下重新运行，即可获取干净的已校验副本。

### 为什么 `bs mcp --http` 返回 `403 Forbidden` 或 `401 Unauthorized`？

`bs mcp --http` 默认要求 Bearer 认证（缺失/无效时返回 `401`），并拒绝意外的浏览器 `Origin` 请求头（`403`）。请确认客户端发送了已配置的 `Authorization: Bearer <token>` 请求头，且与允许的 `Host` 回环地址匹配。

### 为什么 `bs_run` 的 `batch` 步骤会因污点错误失败？

按工具污点拦截会防止 DAG 中较早抓取的不可信输出流入本地路径参数（`local`、`git`、`manifest`、`from_image`、`verify_pin`、`lint`、`target`、`subpath`）。请将本地文件检查拆分为单独的、由用户显式发起的步骤，而不要将网页输出管道传入本地路径。

### 为什么 `bs_run` 响应被截断并附带溢出文件路径？

当响应超出输出上限或配置的 `budget_tokens` 时，`bs` 会将完整输出写入隔离的溢出文件，并返回带文件路径的紧凑摘要。下次调用时请传入 `text_only: true`、调小 `limit` 或仅切片你所需的字段。

### 为什么 `bs` 命令返回 `INVALID_ARGS` 和退出码 `2`？

Clap 或命令校验器拒绝了未知子命令、缺失的必填参数或无效的参数组合。请阅读 JSON `ErrorEnvelope` 中的结构化 `hint`/`suggestion` 与 `example` 字段以获取准确的修正语法。

### 为什么 `bs local` 在已有代码库上返回零条结果？

检查查询过滤器（`--ext`、`--min-size`、`--max-size`、`--mime`）是否排除了目标文件，或者文件是否位于被忽略的点目录（如 `.git`）内。请放宽过滤条件重试，或直接检查指定路径。

### 为什么 `bs safety` 对我的国家代码返回空报告和警告？

无法识别的 `--country` 值会返回包含 `SAFETY_DISCLAIMER` 与可操作警告（列出支持的代码：`US`、`CA`、`GB`、`EU`、`IN`、`SG`、`JP`、`HK`、`AU`、`ZA`、`GLOBAL`）的空 `SafetyReport`。像 `UK`、`England` 与 `United States` 这样的别名会自动归一化。

### 当 `bs safety` 中某个区域订阅源超时时该如何处理？

`bs safety` 采用部分失败弹性设计：超时或非 XML 的区域订阅源会在 `warnings[]` 中记录一条日志，不会阻塞健康订阅源的返回。请使用更窄的 `--country` 过滤器重试，或查看 `warnings[]` 了解哪个上游机构返回了 HTTP 错误。

### 为什么 `bs search` 返回的结果少于 `--limit`？

部分零密钥引擎会对突发请求限流，或者在跨引擎 RRF 去重后剩余的唯一结果较少。请稍作停顿后重试、放宽措辞，或使用更具体的领域/垂直命令（`bs docs`、`bs papers`、`bs git`）。

### 为什么 `bs fetch` 在高度依赖 JavaScript 渲染的单页应用上失败？

虽然 `bs` 能在其沙箱化 QuickJS-NG 运行时（`16 MiB` 堆、`256 KiB` 栈、`5 s` 超时）中处理轻量级挑战，但需要完整 Chromium DOM 执行或已认证浏览器会话的重型客户端 SPA 超出了 HTTP 提取范围。请将此类特定 URL 升级交给无头浏览器工具处理。

### 为什么 `bs` 将某个 PDF 报告为扫描版且仅提取了极少文本？

`pdf_oxide` 仅提取内嵌文本流，并诚实地检测纯图像扫描版 PDF 而不运行 OCR。在 `v0.5.0` 中，Beast Search 不内置 OCR 或视觉模型，因此纯图像扫描版 PDF 需要先经过外部 OCR 处理。

### 为什么 `cargo build` 报错提示不支持 edition `2024` 或 `rust-version 1.101`？

你的本地 Rust 工具链低于 `1.101.0`。请运行 `rustup update stable` 并确认 `rustc --version` 输出 `1.101.0` 或更高版本后再从源码编译。

### 为什么 `bs update` 拒绝安装某个更新归档？

如果 `.sha256` 文件超过 `16 KiB`、归档超过 `128 MiB` 或计算出的 SHA-256 摘要与校验和不匹配，`bs update` 会中止安装。切勿绕过校验和检查；请对照官方 GitHub 发布资产重试。

### 为什么在执行 `bs` 期间我看不到 stderr 进度消息？

当检测到 `--quiet`、`--json`、`CI=1` 或非 TTY stderr 管道时，进度提示会被刻意抑制。这可以保持 JSON stdout 与 CI 日志整洁且易于机器解析。

### 为什么 `bs` 拒绝了 `config.toml` 中配置的 Webhook URL？

`WebhookHook` 会通过 `bs_core::ssrf::validate_url` 校验 URL。本地回环测试服务器（`127.0.0.1`）、私有局域网 IP 与非 HTTP(S) 协议都会被拦截；生产环境请使用公网 HTTPS 端点，单元测试请使用 `DryRunTransport`。

### `bs` CLI 使用哪些退出码？

`0` 表示成功，`1` 表示运行时/操作故障（例如 `AUTH_NOT_CONFIGURED`、`AUTH_VERIFICATION_FAILED` 或网络错误），`2` 表示用法、策略或失败关闭校验失败（`INVALID_ARGS`、`KEYRING_UNAVAILABLE`、`TOS_NOT_ACCEPTED`、`CREDENTIAL_TOO_LARGE`）。

### 为什么当另一个 `bs` 进程正在写入时 `bs` 无法打开本地数据库？

嵌入式 `redb` 数据库在跨进程间使用排他写锁。请等待并发命令完成，或改用不争用写锁的只读查询（`bs status --json`）。

### 为什么 Windows 在保存明文认证文件时报告权限错误？

在 Windows 上使用 `--allow-plaintext-auth-file` 时，`bs` 会通过 `icacls` 应用当前用户 SID ACL。请确保 `%LOCALAPPDATA%\beast-search` 下解析出的缓存目录归你的用户账号所有，且未被受控文件夹访问功能阻止。

### 当 `bs` 在 Cursor 或其他 IDE 宿主中失败时如何调试？

首先在终端直接验证确切的二进制路径与 `--version`，然后运行 `bs status --json` 并手动通过 stdio 测试 `bs mcp`。常见的宿主问题源于过时的 `PATH` 条目、缺少 `allow_local_roots`，或者 `PATH` 中靠前位置存在遮蔽新版的老旧 `bs` 二进制文件。

### 如何为 Bug 报告采集整洁的诊断信息？

请运行 `bs --version`、`bs status --json`，并使用 `--json` 复现失败命令（脱敏任何私密路径或 URL），同时附上你的操作系统名称与版本。切勿将 Cookie、令牌或 `bs auth` 密钥粘贴到公开的 GitHub Issue 中。

## 10. 许可证、治理与社区

### Beast Search（`bs`）以什么许可证分发？

Beast Search 以 **GNU Affero General Public License v3.0 only（`AGPL-3.0-only`）** 发布，详见 [`LICENSE`](../../LICENSE) 与 `Cargo.toml`。如果你修改了 Beast Search 并将其作为网络服务对外提供，`AGPL-3.0-only` 要求你在同一许可证下开放对应的源代码。

### 对于无法采用 `AGPL-3.0-only` 的组织，是否提供商业双重许可？

提供。如 [`CLA.md`](../../CLA.md) 所述，对于合规政策不允许采用 `AGPL-3.0-only` 的组织，维护者可提供替代性的商业双重许可。请通过 GitHub 仓库联系咨询。

### `CLA.md` 是什么版本？它授予哪些权利？

[`CLA.md`](../../CLA.md) 沿用成熟的 **`v0.2.0`** 商业双重许可文本（对应 `AGPL-3.0-only`）。提交贡献即表示你授予永久、全球性、免版税的著作权与专利许可，使项目能够继续以 `AGPL-3.0-only` 及可选商业双重许可方式分发。

### 在提交小型 PR 前我需要单独签署 `CLA.md` 吗？

无需额外的纸质表格：提交 Pull Request、补丁或文档修改即代表同意 [`CLA.md`](../../CLA.md) 中的条款。如果你代表雇主提交贡献，请先确认你已获得同意这些条款的授权。

### 内置 Tier-A 数据包允许使用哪些 SPDX 许可证？

打包进 Beast Search 的 Tier-A 数据包必须严格采用等效公有领域的 SPDX 许可证（`{CC0-1.0, Unlicense, US-Gov-PD}`）。任何缺乏明确兼容献出声明的目录（如 `NOASSERTION` 或 `All Rights Reserved`）都会被降级至仅运行时 Tier-B 或直接丢弃。

### `v0.5.0` 中内置了多少个 Tier-A 数据包？总体积是多少？

`v0.5.0` 内置了 **`10` 个经核验的 Tier-A 数据包**，使用纯 Rust `ruzstd` 压缩，总体积仅 **`636,640` 字节**，远低于 `15,728,640` 字节（`15 MiB`）的硬上限（仅占预算的 `4.05%`）。每条固定引用在 `sources/pack_manifest.toml` 中均包含真实核验的提交 SHA 且 `pin_verified = true`。

### 治理文档中提到的 `96` 条克隆账本是什么？

在 `v0.5.0` 工程期间，共有 **96** 个外部参考仓库在 14 列洁净室克隆账本下接受了审计，记录了固定的 40 位十六进制提交 SHA、SPDX 许可证、检查笔记与洁净室摘要。没有任何不兼容许可证代码被逐字复制，临时克隆均已在阶段门禁通过后删除。

### 为什么 `spdx-license-list` 及类似目录被放在 Tier-B 而非 Tier-A？

当某个仓库缺少根 `LICENSE` 文件或明确的 `CC0-1.0` 献出声明时（例如 `spdx/license-list-data` 返回 `NOASSERTION` 且网页页脚标注“All Rights Reserved”），Beast Search 会拒绝将其打包进 Tier-A。将其排除在 Tier-A 之外可保护下游再分发者免受许可证歧义风险。

### Beast Search 如何治理？

Beast Search 是一个由**维护者主导（maintainer-led）**的开源项目，受 [`GOVERNANCE.md`](../../GOVERNANCE.md) 与 [`MAINTAINERS.md`](../../MAINTAINERS.md) 规范。首席维护者对发布签署、安全姿态、架构不变量与社区治理负最终责任。

### 架构或破坏性变更如何决策？

日常 Bug 修复、测试与文档变更在评审和 CI 通过后即可通过常规 PR 合入。涉及 CLI 参数、`bs_run` MCP schema、crate 边界、覆盖层/数据包集合或安全默认值的破坏性变更，需先在 GitHub Issue 或 PR 中讨论，并必须记录在 [`UPGRADING.md`](../../UPGRADING.md) 中。

### 每个被接纳的 PR 必须保留哪些核心技术不变量？

被接纳的 PR 必须保留：全部 14 个工作区 crate 与 `bs-cli/src/main.rs` 上的 `#![forbid(unsafe_code)]`（`MSRV 1.101`、Edition `2024`、`trim-paths = "object"`）、失败关闭的安全默认值（`allow_local_roots = []`、失败关闭 `bs auth`）、单工具 `bs_run` MCP 界面（`53` 个 action），以及实证验证（`5,099` Rust + `53` 文档 + `71` Go/Py/TS = `5,170` 测试）。

### 应该在哪里报告 Bug、功能请求或文档拼写错误？

请在 [github.com/priaansh-gupta/beast-search](https://github.com/priaansh-gupta/beast-search) 提交 GitHub Issue，并附上 `bs --version`、操作系统详情、精确复现步骤以及预期与实际输出对比。请牢记切勿在公开 Issue 中发布安全漏洞或私密凭据。

### 安全漏洞披露如何处理？

安全报告请严格按照 [`SECURITY.md`](../../SECURITY.md) 通过私密的 GitHub Security Advisories 提交。通常会在 **72 小时**内收到初步确认，随后在修复经过验证后进行协调评估与披露。

### Beast Search 是否有行为准则？

有。所有社区空间、Issue 与 Pull Request 均遵循 [`CODE_OF_CONDUCT.md`](../../CODE_OF_CONDUCT.md)。这有助于保持社区讨论建设性、友善且聚焦于技术本身。

### Beast Search 是否记录了无障碍标准？

有。[`ACCESSIBILITY.md`](../../ACCESSIBILITY.md) 跟踪 CLI 可读性与对屏幕阅读器友好的输出选项。它也记录了纯文本/JSON 替代方案、SVG `aria-label` 属性以及 TUI 人机工学标准。

### Beast Search 的文档覆盖了多少种语言？

Beast Search 在 `i18n/` 目录下维护了 **19 种语言**的翻译文档与本地化 FAQ（`ar`、`bn`、`de`、`es`、`fr`、`hi`、`id`、`it`、`ja`、`ko`、`pl`、`pt-BR`、`ru`、`sw`、`ta`、`tr`、`ur`、`vi` 与 `zh-CN`），并经过 UTF-8 纯净度、链接有效性与精确 FAQ 数量验证。

### 新贡献者上手的最佳方式是什么？

请先阅读 [`CONTRIBUTING.md`](../../CONTRIBUTING.md)、[`GOVERNANCE.md`](../../GOVERNANCE.md) 与 [`AGENTS.md`](../../AGENTS.md)，确认本地工具链为 Rust `1.101.0`，并运行 `cargo test --workspace --no-fail-fast` 验证基线正常。对测试、文档、SDK 体验或解析器边界情况的小型改进都是极佳的首个 PR。

### 第三方贡献者会在发布说明中获得署名吗？

会的。被接纳的贡献会记录在 Git 历史与 [`CHANGELOG.md`](../../CHANGELOG.md) 的发布说明中，每一位帮助完善文档、基准测试或安全报告的贡献者都在推动整个项目变得更好。

### 为 Beast Search 做贡献需要任何专有账号或付费服务吗？

不需要。因为 Beast Search 是零密钥、纯安全 Rust 且由 `5,170` 项离线确定性测试支撑，你可以在本地构建、测试、模糊检查与验证 Pull Request，无需购买任何 API 密钥或云端额度。

### 如何及时获取新的 `bs` 发布与基准测试更新？

在 GitHub 上关注 Releases，查看 [`CHANGELOG.md`](../../CHANGELOG.md) 了解发布说明，浏览 [`BENCHMARKS.md`](../../BENCHMARKS.md) 获取可复现的性能快照，并在需要升级本地二进制时运行 `bs update` 完成安全的 SHA-256 校验更新。
