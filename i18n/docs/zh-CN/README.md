# Beast Search (`bs`) 文档索引

Beast Search (`bs`) 是一款单二进制、免密钥的 Rust CLI 与模型上下文协议（MCP）服务器（`26.647 MiB` stripped 发布二进制文件，`54.16 ms` 中位热启动耗时，`AGPL-3.0-only`），覆盖网页搜索、隐匿抓取、结构化提取、站点爬取、深度研究、开发者查询、OSINT、设计工具及只读本地文件情报。每条命令均在本地运行，无需任何 API 密钥、无需下载无头浏览器，并输出结构可预期的 JSON 或 Markdown。

## 快速开始

安装或构建 `bs` 后，直接在终端运行搜索或抓取：

```bash
# 跨多个并发引擎执行元搜索
bs search "rust async select" --limit 5

# 将网页抓取为干净的 Markdown
bs fetch https://example.com --format md

# 将 Beast Search 注册到你的 IDE 或 AI 客户端（先预览）
bs install-mcp --dry-run
```

全局压缩参数适用于任意命令，用于保护 LLM 上下文预算：

| 参数 | 用途 |
| --- | --- |
| `--text-only` | 去除 Markdown 格式与冗余字段，输出紧凑纯文本。 |
| `--max-chars <N>` | 在 `N` 个字符处安全截断文本输出（UTF-8 与代码块围栏安全）。 |
| `--budget-tokens <N>` | 将文本输出压缩至约 `N` 个 Token（`~4 chars/token`）。 |

## Beast Search 整体架构

```mermaid
flowchart LR
    U["用户 CLI / AI 客户端"] --> CLI["bs CLI (clap)"]
    U --> MCP["bs mcp (stdio / HTTP)"]
    CLI --> CORE["bs-core (TLS fetch + SSRF guard)"]
    MCP --> CORE
    CORE --> CHAL["bs-challenge (offline QuickJS-NG)"]
    CORE --> EXT["bs-extract (HTML to Markdown)"]
    CORE --> CACHE["PageCache (16 pages, 4 MiB, 5m TTL)"]
    CLI --> CFG["config.toml (feature toggles)"]
    MCP --> CFG
```

## 全部 56 篇功能指南

### 核心网页、研究与配置（11）

| 命令 / 主题 | 指南 | 摘要 |
| --- | --- | --- |
| `bs search` / `bs search-batch` | [search.md](search.md) | 并发免密钥元搜索，自动去重结果。 |
| `bs fetch` | [fetch.md](fetch.md) | 隐匿 TLS 网页抓取（`--preset`），转换为干净的 Markdown、纯文本或 HTML。 |
| `bs extract` | [extract.md](../../../docs/extract.md) | 支持 CSS 选择器、正文提取与文件导出的 HTTP 请求。 |
| `bs crawl` | [crawl.md](../../../docs/crawl.md) | 有界站点爬取，支持 `redb` 断点续爬。 |
| `bs map` | [map.md](../../../docs/map.md) | 通过 `/llms.txt`、`/robots.txt` 与 sitemap 发现站点 URL。 |
| `bs batch` | [batch.md](../../../docs/batch.md) | 支持 `$prev.<id>` 输出串联的并发 DAG 工作流。 |
| `bs research` | [research.md](research.md) | 4 阶段零 LLM 研究路由，附带 `[1]..[N]` 引用。 |
| `bs docs` | [docs.md](../../../docs/docs.md) | 实时库文档、`--llms`、`--diff` 与 `--stackoverflow`。 |
| `bs config` | [config.md](../../../docs/config.md) | 持久化 `config.toml` 开关、控制中心与点号键配置。 |
| `sources/` & OPML 2.0 | [sources.md](../../../docs/sources.md) | 14 个故障安全覆盖域与 OPML 2.0 订阅源导入。 |
| `bs-sdk` | [sdk.md](../../../docs/sdk.md) | 安全 Rust SDK，提供类型化构建器、钩子与 SSRF 安全 Webhook。 |

### 开发者、审计、安全与设计（11）

| 命令 | 指南 | 摘要 |
| --- | --- | --- |
| `bs skill-search` (`skill`) | [skill-search.md](../../../docs/skill-search.md) | 静态 Agent 技能发现、安全检查与 SHA-256 锁定。 |
| `bs git` | [git.md](../../../docs/git.md) | Git 情报：多代码托管平台摄取、`--arch` PageRank 架构图与 `--advise` ADR。 |
| `bs pkg` | [pkg.md](../../../docs/pkg.md) | 12 个包注册表、OSV 安全公告、`--latest`、`--check-manifest`、`--upgrade-plan`。 |
| `bs audit` (`seo`) | [audit.md](../../../docs/audit.md) | 125+ 条 SEO/GEO/AEO 规则、4 信号免密钥 `--keywords`、`--a11y`、`--cro`、`redb` PageRank。 |
| `bs hunter` (`osint`) | [hunter.md](hunter.md) | 身份查询：用户名检测、RDAP、CT 子域名、技术栈指纹与 IOC 情报源。 |
| `bs design` | [design.md](../../../docs/design.md) | `DESIGN.md` 提取、`--lint`、`--export dtcg\|css\|tailwind`、`--patterns`、`--breakpoints`。 |
| `bs ui` | [ui.md](../../../docs/ui.md) | 检索 150+ UI 库、50 套主题预设与 23 套 CRO 框架。 |
| `bs fonts` | [fonts.md](../../../docs/fonts.md) | 字体与色彩：113 款精选 + 1,700+ Fontsource 字体、`--scale` 与 `--hygiene`。 |
| `bs colors` | [colors.md](../../../docs/colors.md) | 字体与色彩：WCAG/APCA、`--from-image` PNG 提取（`32 MiB` 上限）、`--combos`、`--shadcn`。 |
| `bs apis` | [apis.md](../../../docs/apis.md) | 检索精选公开 API，支持 `--check` 实时 HTTP/TLS 探测。 |
| `bs free` | [free.md](../../../docs/free.md) | 开发者/学生/初创企业免费额度（`CC BY 4.0`）、`--stack` 与 `--compare`。 |

### 数据、求职、社交与发现（26）

| 命令 | 指南 | 摘要 |
| --- | --- | --- |
| `bs jobs` | [jobs.md](../../../docs/jobs.md) | 跨 ATS API、免费远程源与区域招聘板的职位搜索。 |
| `bs papers` | [papers.md](../../../docs/papers.md) | 学术检索（arXiv、OpenAlex、Semantic Scholar、Europe PMC）+ 合法 OA `--extract`/`--download`。 |
| `bs patents` | [patents.md](../../../docs/patents.md) | 免密钥 Google Patents 检索，支持关键词、受让人与发明人筛选。 |
| `bs academia` | [academia.md](../../../docs/academia.md) | 高校与奖学金（`.ics`、`--compare` Wikidata、`--live-dates`、10 个学生签证门户）。 |
| `bs books` | [books.md](../../../docs/books.md) | 合法开放获取书籍与公版图书馆 + `--extract`/`--download`。 |
| `bs dataset` | [dataset.md](../../../docs/dataset.md) | 跨 Hugging Face、Zenodo、OpenML、World Bank、OWID 与 Data.gov 的免密钥数据集搜索。 |
| `bs news` | [news.md](../../../docs/news.md) | 258 个已验证 RSS/Atom 源、OPML 2.0、Forex Factory 与开发者资讯源。 |
| `bs reddit` | [reddit.md](../../../docs/reddit.md) | Reddit 搜索、帖子、评论树与用户历史。 |
| `bs youtube` | [youtube.md](../../../docs/youtube.md) | YouTube 搜索、`--list-tracks` 字幕轨、转录稿及可选 `compact_stt` 钩子。 |
| `bs x` | [x.md](../../../docs/x.md) | 公开 X / Twitter 帖子与主页发现。 |
| `bs linkedin` | [linkedin.md](../../../docs/linkedin.md) | 公开 LinkedIn 主页与帖子发现。 |
| `bs insta` | [insta.md](../../../docs/insta.md) | 公开 Instagram 主页与帖子发现。 |
| `bs facebook` | [facebook.md](../../../docs/facebook.md) | 公开 Facebook 主页与帖子发现。 |
| `bs tiktok` | [tiktok.md](../../../docs/tiktok.md) | 公开 TikTok 视频与创作者发现。 |
| `bs doomscroll` | [doomscroll.md](../../../docs/doomscroll.md) | 跨 Reddit、News、YouTube、GitHub 与 X 的多平台趋势雷达。 |
| `bs intent` | [intent.md](../../../docs/intent.md) | 发现用户痛点、替代方案与实操意图。 |
| `bs communities` | [communities.md](../../../docs/communities.md) | 免密钥 Discord、Threads、WhatsApp、Reddit、Facebook 与 X 社区。 |
| `bs music` | [music.md](../../../docs/music.md) | CC0/开放 MusicBrainz、Cover Art、ListenBrainz、LRCLIB、Radio Browser 与 `--kind sfx`。 |
| `bs sponsors` | [sponsors.md](../../../docs/sponsors.md) | 活动、供应商与赞助商：OpenCollective GraphQL v2、GH Sponsors HTML、JSON-LD、ProPublica 990。 |
| `bs shop` | [shop.md](shop.md) | 购物与优惠券：Open Facts、Open Prices、Wikidata GTIN、汇率换算、出行链接与 WAF 诊断。 |
| `bs deals` | [deals.md](deals.md) | 购物与优惠券：CheapShark、OzBargain/DealNews RSS、官方优惠与优惠券农场拦截名单。 |
| `bs investors` | [investors.md](../../../docs/investors.md) | 初创、投资人与拨款：SEC EDGAR `Form D`/`Form C`、`Form ADV` 链接与开放目录。 |
| `bs visas` | [visas.md](../../../docs/visas.md) | 出行、签证与地图：15 个官方政府门户、8 种类型与防钓鱼校验。 |
| `bs startups` | [startups.md](../../../docs/startups.md) | 初创、投资人与拨款：`--mode launches\|funding\|funded\|launch\|sponsors\|investors`。 |
| `bs media` | [media.md](../../../docs/media.md) | 免密钥 Wikimedia、Openverse、NASA、Archive、Met、Art Institute、Iconify、Poly Haven（`gif`/`3d`）。 |
| `bs maps` | [maps.md](../../../docs/maps.md) | 出行、签证与地图：OpenStreetMap Nominatim/Overpass（`--preset`）或 Google Maps。 |

### 本地文件、MCP 与运维（8）

| 命令 / 主题 | 指南 | 摘要 |
| --- | --- | --- |
| `bs local` / `bs find` | [local.md](local.md) | 只读本地文件搜索、属性/MIME 伪造检测、压缩包查看、去重、威胁扫描与 AI 会话检索。 |
| `bs mcp` | [mcp.md](mcp.md) | 通过 `stdio` 或 Streamable HTTP（`/mcp`）运行 MCP 服务器。 |
| Skills & Plugins | [skills.md](../../../docs/skills.md) | 内置技能定义与插件集成指南。 |
| `bs install` (`install-mcp`) | [install-mcp.md](install-mcp.md) | 将 Beast Search 注册到受支持的 IDE 与 AI 客户端。 |
| `bs uninstall` (`uninstall-mcp`) | [uninstall.md](../../../docs/uninstall.md) | 从本地 IDE 与客户端中精准移除 Beast Search 条目。 |
| `bs bench` | [bench.md](../../../docs/bench.md) | 运行反爬检测、搜索质量与 CLI 冒烟基准测试。 |
| `bs update` (`upgrade`) | [update.md](../../../docs/update.md) | 检查或安装经过校验的 GitHub Release 更新。 |
| `bs shell` | [shell.md](../../../docs/shell.md) | 终端交互式 `bs>` REPL 会话。 |

## 可选本地 AI（`Vision, OCR & Embeddings`）

Beast Search 运行**无需任何本地或云端 AI 模型**。针对视觉提取、OCR 与向量嵌入的可选、**默认关闭**的 Sidecar 集成钩子位于 `bs-core/src/local_ai.rs`，需要本地多模态增强的团队可显式启用，而不会膨胀默认二进制体积或引入强制依赖。

## 许可证与诚实的免密钥设计

Beast Search 采用 **`AGPL-3.0-only`** 许可（参见 [`LICENSE`](../../../LICENSE) 以及记录 `CC BY 4.

核心的搜索、抓取、提取、爬取、站点映射、文档查询、研究、包元数据与开放数据集均无需 API 密钥。对于具有严格登录墙的社交平台，除非传入可选 Cookie 文件或外部 CDP 端点，否则可能仅返回部分公开结果。每次网络调用都会强制执行 SSRF 检查，默认拦截内网、回环及云元数据地址。
