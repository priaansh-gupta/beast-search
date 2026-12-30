# 本地文件搜索、只读文件分析与 AI 会话检索（`bs local`）

`bs local`（别名 `bs find` / `bs files`）支持模糊路径、Tantivy BM25 内容与混合排序搜索本地项目文件，支持监听已授权目录变更、检索 9 家工具的本地 AI 编程会话日志，并提供 **100% 只读文件分析**（`--props`、`--all-drives`、`--list-archive`、`--duplicates`、`--scan`、`--check-scanners`）。默认采用**失败关闭（fail-closed）**的 `allow_local_roots` 白名单，并无条件屏蔽 `.git`、`.ssh`、`.env*` 与凭据文件。

## 第 1 部分 — 功能概览

在开发机上查找某份笔记、配置键、伪装成文档的可执行文件或上周的 AI 调试记录，不该被迫把整个主目录上传云端或常驻笨重的索引守护进程。

`bs local` 将快速路径搜索、BM25 内容检索、免解压归档查看、SHA-256 重复文件查找与纯 Rust 启发式威胁扫描全部装进单一零密钥二进制文件。默认情况下本地访问处于关闭状态，只有在你明确通过 `--root` / `--allow-local-root` 或 `config.toml` 授权目录后才会运行，且绝不执行静默破坏性操作。

## 第 2 部分 — 技术参考

### 架构图

```mermaid
flowchart LR
    A["bs local / find / files (CLI / MCP)"] --> B{"子模式"}
    B -- "--sessions" --> C["会话发现 (9 个提供商)"]
    C --> D["敏感路径过滤"]
    D --> E["模糊 / 片段排序 (<=8 MiB/文件)"]
    B -- "intel 参数" --> INTEL["只读分析 (bs-local::intel)"]
    INTEL --> IP["--props (SHA-256 + MIME 伪造检测)"]
    INTEL --> IA["--all-drives / --list-archive / --duplicates"]
    INTEL --> IS["--scan (YARA 类规则 + git 标记) / --check-scanners"]
    B -- "search / --watch" --> F["SecurityPolicy (fail-closed allow_local_roots)"]
    F --> G{"敏感路径?"}
    G -- 是 --> H["LocalError::SensitivePathDenied"]
    G -- 否 --> I{"--watch?"}
    I -- 是 --> J["LocalWatcher (实时事件)"]
    I -- 否 --> K["模糊 / Tantivy BM25 / 混合"]
    E --> O["文本或 JSON 输出"]
    IP --> O
    IA --> O
    IS --> O
    J --> O
    K --> O
```

### 常用参数与示例

```bash
bs local "Cargo.toml" --root . --json
bs local "SlidingWindowCounter" --allow-local-root ./crates --mode bm25
bs local "mcp_mode" --sessions --json
bs local --props ./suspicious.pdf --json
bs local --list-archive ./bundle.tar.gz
bs local --duplicates --root ./docs --json
bs local --scan ./download.bin --json
bs local --check-scanners
```

### 安全与边界

- **失败关闭：** `allow_local_roots` 为空且未显式传 `--root` 时拒绝一般文件搜索。
- **敏感路径黑名单：** 无条件拦截 `.git`、`.ssh`、`.gnupg`、`.aws`、`.kube`、`.azure` 以及 `.pem`、`.key`、`.p12`、`.pfx`、`.kdbx` 等密钥与凭据文件。
- **100% 本地与零密钥：** 不发起任何网络请求，不上传、不自动执行任何被扫描文件。

[文档索引](README.md) · [主页](../../../README.md)
