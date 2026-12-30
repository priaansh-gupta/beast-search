# 安装 Beast Search MCP（`bs install` / `bs install-mcp`）

`bs install`（别名 `bs install-mcp`）可自动检测最多 12 种受支持的 AI IDE 和 CLI，将现有配置文件备份为 `.bak`，并以原子方式注册原生 `bs` 二进制文件，不会覆盖其他并列的 MCP 服务器。在终端中不带参数运行即可启动交互式 3 步向导，也可以传入 `--client`、`--mode`、`--tools`、`--dry-run` 或 `-y` 进行脚本化配置。

## 第 1 部分 — 功能概览

手动为每个编程助手配置 MCP 服务器，往往需要在不同的 JSON 或 TOML 文件之间来回查找，还要记住根键是 `mcpServers`、`servers`、`context_servers` 还是 `mcp`，并避开 Windows 上 `.cmd` 或 `.bat` 包装脚本的兼容陷阱。只要漏掉一个逗号，就可能让编辑器的整个 MCP 配置失效。

`bs install`（别名 `bs install-mcp`）会自动识别最多 12 款 AI IDE 与 CLI，把原有文件备份为 `.bak`，并以原子写入方式注册原生 `bs` 二进制文件（v0.5.0，MSRV `1.101`，单工具 `bs_run`，`53` 个规范 action）——其余 MCP 服务完全不受影响。你可以使用交互式向导、通过 `--dry-run` 预览变更，或用 `-y` 一键完成脚本化部署，以极低上下文开销接入。

## 第 2 部分 — 技术参考

### 架构图

<!-- sanitize:comparison-start -->
```mermaid
flowchart LR
    A["bs install (CLI)"] --> B["resolve_native_binary_path"]
    B --> C{"交互式 TTY 且无参数?"}
    C -- 是 --> D["3 步向导 (mode -> tools -> clients)"]
    C -- 否 --> E["detect_clients 或 --client"]
    D --> F["备份 (*.bak)"]
    E --> F
    F --> G{"客户端格式"}
    G -- "Antigravity" --> H["插件目录 (不含 agents/ 目录)"]
    G -- "Codex" --> I["TOML [mcp_servers.beast-search]"]
    G -- "VS Code / Zed / OpenCode" --> J["JSON (servers / context_servers / mcp)"]
    G -- "Claude / Cursor / Gemini / Windsurf / Cline" --> K["JSON (mcpServers)"]
    H --> L["atomic_write_utf8"]
    I --> L
    J --> L
    K --> L
```
<!-- sanitize:comparison-end -->

### CLI 语法与参数

```text
bs install [OPTIONS]
bs install-mcp [OPTIONS]
```

| 参数 | 默认值 | 说明 |
| --- | --- | --- |
<!-- sanitize:comparison-start -->
| `--client <CLIENT>` | 自动检测 | 指定单个客户端：`antigravity`、`claude`、`claude-code`、`claude-desktop`、`cursor`、`codex`、`gemini`、`vscode`、`windsurf`、`cline`、`zed`、`opencode`。 |
<!-- sanitize:comparison-end -->
| `--dry-run` | `false` | 仅打印计划写入的更改，不修改任何文件。 |
| `-y`, `--yes` | `false` | 跳过交互提示，自动配置所有已检测到的客户端。 |
| `--mode <MODE>` | `lean` | 注册的 MCP 模式：`lean`、`discover`、`full` 或 `custom`。 |
| `--tools <LIST>` | 无 | 逗号分隔的启用工具列表（自动启用 `--mode custom`）。 |

常见示例：

```bash
bs install
bs install --dry-run
bs install -y --mode discover
bs install-mcp --client cursor --tools search,fetch,docs,pkg,research
bs install --client antigravity --mode lean
```

### 支持的客户端与配置路径

<!-- sanitize:comparison-start -->
| 客户端标识 | 顶层键 / 格式 | 默认路径 |
| --- | --- | --- |
| `antigravity` | 插件目录 + `mcpServers` | `~/.gemini/config/plugins/beast-search/` |
| `claude` | `mcpServers` (JSON) | `~/.claude.json` |
| `claude-code` | `mcpServers` (JSON) | `~/.claude/settings.json` |
| `claude-desktop` | `mcpServers` (JSON) | Windows `%APPDATA%\Claude\claude_desktop_config.json`；macOS `~/Library/Application Support/Claude/claude_desktop_config.json`；Linux `~/.config/Claude/claude_desktop_config.json` |
| `cursor` | `mcpServers` (JSON) | `~/.cursor/mcp.json` |
| `codex` | `[mcp_servers.beast-search]` (TOML) | `~/.codex/config.toml` |
| `gemini` | `mcpServers` (JSON) | `~/.gemini/settings.json` |
| `vscode` | `servers` (JSON) | `%APPDATA%\Code\User\mcp.json` / macOS `~/Library/Application Support/Code/User/mcp.json` / Linux `~/.config/Code/User/mcp.json` |
| `windsurf` | `mcpServers` (JSON) | `~/.codeium/windsurf/mcp_config.json` |
| `cline` | `mcpServers` (JSON) | `<Code User>/globalStorage/saoudrizwan.claude-dev/settings/cline_mcp_settings.json` |
| `zed` | `context_servers` (JSON) | Windows `%APPDATA%\Zed\settings.json`；macOS/Linux `~/.config/zed/settings.json` |
| `opencode` | `mcp` (JSON, `type: "local"`) | `~/.config/opencode/opencode.json` |
<!-- sanitize:comparison-end -->

### 安全、备份与零密钥边界

- **原子写入与重试：** 先写入同级临时文件，调用 `sync_all()`，并对 Windows 瞬时 `PermissionDenied` 重命名锁按 `10, 20, 50, 100, 200ms` 退避重试。
- **自动备份：** 替换前始终把现有配置复制为 `<filename>.bak`。
- **严格 JSON 解析：** 如果已有 JSON 文件格式损坏，会直接报错而不会盲目覆盖。
- **零 API 密钥与零网络请求：** 安装过程完全本地完成，不改动任何其他 MCP 服务配置。

[文档索引](README.md) · [主页](../../../README.md)
