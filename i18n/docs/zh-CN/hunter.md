# 身份与域名查询 Identity Lookup（`bs hunter` / `bs osint`）

**Identity Lookup**（`bs hunter`，别名 `bs osint`）可在 **480 条用户名规则** 中检查账号占用情况，执行 **IANA RDAP** 域名注册查询，通过证书透明度日志（`crt.sh`）枚举被动子域名，使用 **60 条技术指纹** 无浏览器识别站点技术栈，并查询零密钥 **TweetFeed Threat-Intel IOC** 威胁情报源。

返回 [文档索引](README.md) · [技能安全](../../../docs/skill-search.md) · [职位](../../../docs/jobs.md) · [APIs](../../../docs/apis.md)

## 第 1 部分 — 功能概览

想确认某个品牌用户名是否已被注册、核实可疑域名的注册信息，或排查某个指标是否出现在近期威胁情报中，往往要在五个不同网站之间来回切换，还经常遇到限流、验证码或付费墙。

Identity Lookup 把这些被动侦察能力集成进单一 Rust 二进制工具中，无需启动浏览器、无需 Python 环境、也无需管理 API 密钥。安全分析师用它初筛钓鱼域名和 IOC，创业者在发布产品前检查全网同名账号，开发者则能几秒内查看公开站点的技术栈与域名到期时间。

## 第 2 部分 — 技术参考

### 架构图（`v0.2.0`）

```mermaid
flowchart LR
    In["目标: 用户名 / 域名 / URL / IP / 哈希"] --> R["Identity Lookup 路由<br/>(bs hunter / bs osint / MCP: osint)"]
    R -->|"--handle"| H["480 条用户名规则"]
    R -->|"--rdap"| RD["IANA RDAP 查询"]
    R -->|"--subdomains"| CT["crt.sh 证书透明度"]
    R -->|"--tech"| TF["60 条技术指纹<br/>(HTTP 头与 HTML，无浏览器)"]
    R -->|"--ioc / --check-*"| IO["IOC 模式<br/>(TweetFeed 威胁情报)"]
    H --> Norm["SSRF 安全合并与 --limit"]
    RD --> Norm
    CT --> Norm
    TF --> Norm
    IO --> Norm
    Norm --> Out["纯文本或 --json"]
```

### CLI 语法与参数

```text
bs hunter [target] [OPTIONS]
bs osint [target] [OPTIONS]
```

| 参数 | 默认值 | 说明 |
| :--- | :--- | :--- |
| `[target]` | `--ioc`/`--check-*` 可选 | 用户名、域名或 URL。 |
| `--handle` | `false` | 按 **480 条用户名规则** 探测公开账号。 |
| `--rdap` | `false` | 执行 IANA RDAP 域名查询。 |
| `--subdomains` | `false` | 通过 `crt.sh` 查询被动子域名。 |
| `--tech` | `false` | 运行 **60 条技术指纹** 识别。 |
| `--ioc` | `false` | 查询零密钥 TweetFeed IOC 威胁情报源。 |
| `--ioc-window <win>` | `today` | 时间窗口：`today`、`week`、`month`、`year`。 |
| `--ioc-type <type>` | 全部 | 过滤类型：`url`、`domain`、`ip`、`sha256`、`md5`。 |
| `--check-url` / `--check-ip` / `--check-hash` | 无 | 针对 IOC 源校验单个指标。 |
| `--limit <n>` | 无 | 限制探测站点或返回行数。 |
| `--json` | `false` | 输出结构化 JSON。 |

### 示例

```bash
bs hunter octocat --handle --limit 50 --json
bs hunter example.com --rdap
bs hunter example.com --subdomains --json
bs hunter https://example.com --tech
bs hunter --ioc --ioc-window week --ioc-type domain --limit 20
bs hunter --check-ip 203.0.113.10 --json
```

### 安全与边界

- 仅访问被动、公开、零密钥端点；不做主动端口扫描、爆破或私有 WHOIS 去匿名化。
- MCP 工具名：`osint`（别名 `hunter`），在 `full`（`41` 个工具）、`custom` 与 `discover`（`2` 个工具）模式中可用。

[文档索引](README.md) · [主页](../../../README.md)
