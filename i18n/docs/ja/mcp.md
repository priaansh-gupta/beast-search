# Beast Search MCP サーバー (`bs mcp`)

> <!-- v0.5.0-sync -->**`v0.5.0` 同期メモ:** MSRV `1.101`・`14` 純粋 safe-Rust クレート・`bs_run` 単一ツール MCP（`53` 正規アクション、`markets` #53）・`1` 統合スキル + `7` リファレンス・`5,099` Rust / `5,170` 合計テストに対応。最新の英語正本は [docs/README.md](../../../docs/README.md) を参照してください。

`bs mcp` は、Beast Search を `stdio`（既定）または Streamable HTTP (`/mcp`) 経由の Model Context Protocol (MCP) サーバーとして公開します。**39 ツール** に対して 4 つの公開モード（`lean`、`discover`、`full`、`custom`）を備え、Web・開発・調査・ローカルの各機能へアクセスしつつ、AI コーディングアシスタントのコンテキスト予算を低く保てます。

## パート 1 — 製品概要

何十個もの冗長なツール定義を毎回の会話に読み込むと、質問を投げる前から AI アシスタントのコンテキストウィンドウを消費してしまいます。結果として、本来の作業領域を確保するために便利なツールを無効にせざるを得なくなります。

Beast Search は、1 つの軽量なローカルサーバー内に柔軟な公開ティアを用意することでツール定義の肥大化を解消します。動的ディスカバリ用の 2 ツールだけで極限までスリムに保つことも、検索と読み込みだけに絞ることも、必要に応じてコンパクト／フル公開に切り替えることも可能です。自己修復エラー案内と巨大出力の自動切り詰めも標準装備しています。

主な利用者:

- **開発者**: 未使用スキーマにプロンプト予算を奪われず、AI アシスタントを高速・集中状態に保ちたい方。
- **チーム・セルフホスター**: 複数コンテナのクラウド API ブリッジを 1 つのローカルツールサーバーに置き換えたい方。
- **エージェント開発者**: 専門的な Web 調査ツールをオンデマンドで発見・呼び出したい方。

---

## パート 2 — 技術リファレンス

### アーキテクチャ図

```mermaid
flowchart LR
    A["MCP ホスト (IDE / エージェント)"] --> B{"トランスポート"}
    B -- "stdio (既定)" --> C["serve_stdio"]
    B -- "--http (/mcp)" --> D["serve_http (axum)"]
    D --> E["Auth / Host / Origin + Rate Limiter (120/60s)"]
    C --> F["McpServer (4 公開モード)"]
    E --> F
    F -- "lean (1,033 chars)" --> G["search + fetch"]
    F -- "discover (1,022 chars, -96.3%)" --> H["search_tools + call_tool"]
    F -- "full (39 tools, 25,680 / 12,952 compact)" --> I["全 39 ツール"]
    F -- "custom" --> J["--tools / config.toml"]
    G --> K["Work Semaphore (4) + PageCache (16 / 4 MiB / 5m TTL)"]
    H --> K
    I --> K
    J --> K
    K --> L["ツールクレート + スピルファイル保護 (<=8 MiB/file)"]
    L --> M["エラー時の自己修復 ErrorEnvelope"]
```

### CLI 構文とフラグ

```text
bs mcp [OPTIONS]
```

| フラグ | デフォルト | 説明 |
| --- | --- | --- |
| `--http` | `false` | `stdio` ではなく Streamable HTTP (`POST /mcp`) で配信。 |
| `--host <HOST>` | `127.0.0.1` | `--http` 用のバインドホスト。 |
| `--port <PORT>` | `8080` | `--http` 用のバインドポート。 |
| `--auth-token <TOKEN>` | env `BEAST_MCP_AUTH_TOKEN` | `--http` 用の共有 Bearer トークン。 |
| `--allowed-host <HOST>` | なし | DNS リバインディング保護用に許可する `Host` ヘッダー値（複数指定可）。 |
| `--no-auth` | `false` | 非ループバックインターフェース上で認証なしの `--http` を許可。 |
| `--mode <MODE>` | `lean` | ツールプロファイル: `lean`、`discover`、`full`、`custom`。 |
| `--compact-schemas` | `false` | `tools/list` および遅延ディスカバリスキーマから冗長な説明や注釈を除去。 |
| `--tools <LIST>` | なし | カンマ区切りの有効 MCP ツール一覧（`--mode custom` と併用）。 |
| `--extended-params` | `false` | `lean` モードの `fetch` に `format` と `css_selector` を追加公開。 |
| `--wrap-untrusted` | `false` | 外部の非信頼ツール応答をプロンプトインジェクション境界タグで明示的に囲む。 |
| `--no-fallbacks` | `false` | ブロック時のリンクプレビュー用フォールバック UA を無効化。 |
| `--cdp-url <WS_URL>` | なし | 任意の外部 Chromium WebSocket CDP エンドポイント (`ws://...`)。 |

グローバル圧縮フラグ (`--text-only`、`--max-chars <N>`、`--budget-tokens <N>`) も `bs mcp` に適用できます。

よく使う例:

```bash
# lean モード (search + fetch) での既定 stdio サーバー
bs mcp

# コンパクトスキーマ付き 2 ツール段階的ディスカバリルーター
bs mcp --mode discover --compact-schemas

# stdio 上でカスタムサブセットを利用
bs mcp --mode custom --tools search,fetch,docs,pkg,research

# Bearer 認証と Host 許可リスト付き Streamable HTTP
BEAST_MCP_AUTH_TOKEN=secret bs mcp --http --host 127.0.0.1 --port 8080 --allowed-host localhost:8080
```

### MCP モードとそのまま使える JSON

`discover` モードでは、`tools/list` は `call_tool` と `search_tools` のみを公開します。

`search_tools` リクエスト例:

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

`call_tool` リクエスト例:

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

標準的な手動 `mcpServers` 設定スニペット:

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

### `config.toml` 設定項目

`--tools` を指定せずに `--mode custom` を実行すると、`bs mcp` は `config.toml` から `enabled_tools` を読み込みます。`local` ツール用の `allow_local_roots` も参照します。

```toml
mcp_mode = "lean"
enabled_tools = ["search", "fetch"]
allow_local_roots = []
```

### キャッシュ、レート制限、安全ルール

- **`PageCache` (`bs-mcp`):** `(url, format, outline, prune, no_links, max_chars)` をキーとするメモリ内 LRU キャッシュ。最大 `16` ページ (`KEPT_PAGES`)、合計 `4 MiB` (`MAX_CACHE_BYTES`)、TTL `5 分` (`PAGE_TTL = 300s`)。
- **`fetch` チャンク分割:** 1 チャンク最大 `40,000` 文字 (`PAGE_CHARACTERS`)。続きは `offset` を渡して取得します。
- **同時実行数:** ツール呼び出しは同時 `4` 件まで (`WORK_CONCURRENCY`)。
- **HTTP トランスポート制限 (`--http`):** `POST /mcp` のボディ上限は `1 MiB` (`MAX_BODY`)、クライアント IP ごとに `60` 秒あたり `120` リクエストのスライディングウィンドウ制限を適用し、`Origin` / `Host` ヘッダーで DNS リバインディングを防止します。非ループバックインターフェースでは `--no-auth` を明示しない限り Bearer 認証が必須です。
- **プロンプトインジェクション境界:** 外部コンテンツを区切るには `--wrap-untrusted` を指定します。
- **自己修復エラー例:** 無効な CDP URL はサーバー起動前に明示的な検証エラーで停止し、`discover` モードで不明なツールを呼ぶと `search_tools` の確認を案内します。

### キーレス運用の現実的な境界

- コアの `search`、`fetch`、`docs`、`research`、`pkg`、`dataset`、`jobs`、`books`、`ui`、`fonts`、`colors`、`apis`、`free` は API キーも外部ヘッドレスブラウザも不要です。
- 制限付き SNS ソース（X、LinkedIn、Instagram、TikTok、レート制限された Reddit エンドポイントなど）は、黙って空結果を返さず明示的な警告を返します。
- `--cdp-url` は任意であり、自分で起動済みのブラウザがある場合のみ接続します。

### よくある質問 (FAQ)

**どの MCP モードから始めるべきですか？**
最小のコンテキストコストで Web 検索と取得だけを使いたい場合は `lean`、2 つのルーターツール（`search_tools` と `call_tool`）から全ドメインにアクセスしたい場合は `discover` がおすすめです。

**`--http` に認証は必要ですか？**
ループバック (`127.0.0.1`) はローカルクライアント向けに動作します。非ループバックで待ち受ける場合は `--auth-token`（または `BEAST_MCP_AUTH_TOKEN`）を設定してください。未認証のリモートバインドは `--no-auth` を付けない限り拒否されます。

**ツール定義によるトークン消費を減らすには？**
`--mode discover` と `--compact-schemas` を併用してください。`name`、`inputSchema.type`、`required`、`enum`、ネストしたプロパティ型を保ったまま冗長な説明文と注釈を取り除きます。

## `v0.2.0` 検証済みスキーマティア & 自己修復

| MCP モード | ツール数 | RPC 文字数 | Tools JSON | 推定トークン | `full` 比削減率 |
| --- | --- | --- | --- | --- | --- |
| **`discover`** | `2` (`search_tools`, `call_tool`) | **`1,022`** | `941` | `~235` | **`-96.3%`** |
| **`lean`** | `2` (`search`, `fetch`) | **`1,033`** | `989` | `~247` | — (`1,100` 文字上限未満) |
| **`full --compact-schemas`** | **`39`** | **`12,952`** | `12,871` | `~3,218` | **`-49.7%`** |
| **`full`** | **`39`** | **`25,680`** | `25,599` | `~6,400` | ベースライン |

- **スピルファイル切り詰め保護:** 過大なツール出力はその場で圧縮され、ローカルのスピルファイル (`MAX_SPILL_FILE_BYTES = 8 MiB`、`MAX_SPILL_FILES = 32`、`MAX_SPILL_TOTAL_BYTES = 32 MiB`) に保存されたうえで `[Truncated — Full output saved: <path>]` のヒントを付けます。
- **自己修復 `ErrorEnvelope`:** エラー時は `blocked_captcha`、`rate_limited`、`upstream_timeout`、`not_found`、`network_error`、`invalid_query` などの構造化診断とともに `did_you_mean`、`retry_example`、`hint` を返し、エージェントが 1 ターンで自己修正できます。
- **非ブロッキングの初回案内:** `first_run_seen == false` かつ `remind_after_sessions` 未設定の場合、`mcp` は `stdio` をブロックしたりチャットでキー/OTP を求めたりせず、4 択の短いヒント（既定のキー不要 Lean、モード/機能カスタマイズ、SNS のみ任意の BYOK 案内、後で通知）を表示します。

[ドキュメント一覧](../../../docs/README.md)
