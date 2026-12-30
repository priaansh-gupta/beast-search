# Beast Search `fetch`: ステルス Web ページ取得と Markdown 変換

> <!-- v0.5.0-sync -->**`v0.5.0` 同期メモ:** MSRV `1.101`・`14` 純粋 safe-Rust クレート・`bs_run` 単一ツール MCP（`53` 正規アクション、`markets` #53）・`1` 統合スキル + `7` リファレンス・`5,099` Rust / `5,170` 合計テストに対応。最新の英語正本は [docs/README.md](../../../docs/README.md) を参照してください。

`bs fetch` はブラウザ相当の TLS 偽装で Web ページを取得し、必要に応じてオフラインの QuickJS でボット対策チャレンジを解決し、HTML をクリーンな Markdown・プレーンテキスト・生 HTML へ変換します。ヘッドレス Chromium のインストール不要で、1 つのバイナリとしてローカルで動作します。

## パート 1 — 製品概要

現代の Web ページを単純なスクリプトで読み込むと、ボット確認画面に阻まれたり、ナビゲーションのノイズに本文が埋もれたり、ドキュメントを数段落読むためだけに重いブラウザを起動する羽目になったりします。

Beast Search は、ドキュメント・ブログ・公開フォーラムから読みやすい Markdown を直接取得します。軽量フォーマットのネゴシエーションやノイズ除去を自動で行い、一般的なページチェックも素早く処理するため、重いデスクトップブラウザやページ単位のクラウド課金は不要です。

主な利用者:

- **ライター・リサーチャー**: 煩雑な Web 記事を数秒で読みやすいノートに変換したい方。
- **エンジニア**: 重いブラウザ自動化のオーバーヘッドなしで最新ドキュメントを取得したい方。
- **AI アシスタント**: コンテキストウィンドウを節約しながら Web ページを簡潔に読み込みたい方。

---

## パート 2 — 技術リファレンス

### アーキテクチャ図

```mermaid
flowchart LR
    URL["対象 URL (http / https)"] --> SSRF["SSRF ガード (bs-core)"]
    SSRF --> TLS["ステルス TLS 取得 (safari/chrome/firefox/edge)"]
    TLS --> CHK{"ボットチャレンジ？"}
    CHK -- "はい" --> QJS["オフライン QuickJS ソルバー (bs-challenge)"]
    CHK -- "いいえ" --> EXT["bs-extract (HTML → md/text/html)"]
    QJS --> EXT
    EXT --> AI{"任意の local_ai サイドカー？"}
    AI -- "オフ (既定) / 未設定" --> CACHE["PageCache (16 ページ, 4 MiB, 5 分 TTL)"]
    AI -- "設定済み" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> CACHE
    CACHE --> OUT["チャンク出力 (40,000 文字/チャンク)"]
```

### CLI 構文とフラグ

```bash
bs fetch <URL> [--format <md|text|html>] [-s|--css <SELECTOR>] \
  [--impersonate <safari|chrome|firefox|edge|random|none>] \
  [--no-fallbacks] [--no-challenges] [--timeout <MS>] \
  [--raw] [--outline] [--no-links] [--json]
```

| フラグ | デフォルト | 説明 |
| --- | --- | --- |
| `<URL>` | 必須 | 取得対象の `http://` または `https://` URL。 |
| `--format <FMT>` | `md` | 出力形式 (`md`、`markdown`、`text`、`html`)。 |
| `-s`, `--css <SEL>` | なし | 一致する要素のみを抽出する任意の CSS セレクタ。 |
| `--impersonate <PROF>` | `safari` | ブラウザ TLS 偽装プロファイル (`safari`、`chrome`、`firefox`、`edge`、`random`、`none`)。 |
| `--no-fallbacks` | `false` | ブロック時のリンクプレビュー用フォールバック UA を無効化。 |
| `--no-challenges` | `false` | オフライン QuickJS によるボットチャレンジ解決を無効化。 |
| `--timeout <MS>` | `30000` | 取得全体のタイムアウト（ミリ秒）。 |
| `--raw` | `false` | Markdown ネゴシエーションとコンテンツ整理を無効化。 |
| `--outline` | `false` | 文字オフセット付きの H1-H3 見出しアウトラインを先頭に付与。 |
| `--no-links` | `false` | リンクテキストを残したままハイパーリンク先 URL を削除。 |
| `--json` | `false` | 整形テキストの代わりに構造化 JSON を出力。 |

### 入力形式

- 完全な HTTP/HTTPS URL: `bs fetch https://example.com/docs`
- CSS セレクタによるピンポイント抽出: `bs fetch https://example.com -s "article main"`
- MCP での長文ページ閲覧: 前回チャンク末尾の `offset` を渡すことで、再取得せずキャッシュから次の `40,000` 文字を読めます。

### MCP ツールと JSON 例

`fetch` は `lean`、`discover`、`full`、`custom` の各 MCP モードで利用できます。`lean` モードでは、`--extended-params` を指定しない限り `url` と `offset` のみが公開されます（指定時は `format` と `css_selector` が追加）。`full` と `custom` では `raw`、`outline`、`no_links`、`max_chars` も利用可能です。

```json
{
  "name": "fetch",
  "arguments": {
    "url": "https://example.com/guide",
    "offset": 0,
    "format": "markdown",
    "outline": true
  }
}
```

出力例:

```markdown
# Example Guide
Source: https://example.com/guide

## Outline
- H1 Example Guide (offset 0)
- H2 Installation (offset 142)

## Installation
Install the single binary and run `bs --help`.
```

### `config.toml` 設定項目

```toml
[features.fetch]
enabled = true            # Enable bs fetch
extract = true            # Enable bs extract
map = true                # Enable bs map
crawl = true              # Enable bs crawl
offline_challenges = true # Enable offline QuickJS challenge solving
```

### キャッシュ、レート制限、自己修復エラー

- MCP の `fetch` は抽出したページをメモリ内 LRU キャッシュに保持します (`KEPT_PAGES = 16`、`MAX_CACHE_BYTES = 4 MiB`、`PAGE_TTL = 5 minutes`)。
- キャッシュキーは `url`、`format`、`outline`、`prune`、`no_links`、`max_chars` を含みます。`css_selector` 指定時はキャッシュをバイパスします。
- 応答は最大 `40,000` 文字ごとのチャンク (`PAGE_CHARACTERS = 40_000`) と、続きを読むための `offset` ポインタ付きで返されます。
- MCP ツールの同時実行数は 4 に制限されています (`WORK_CONCURRENCY = 4`)。

自己修復エラーエンベロープ例 (`--json`):

```json
{
  "error": "unsupported --impersonate 'opera'",
  "why": "The requested TLS impersonation profile is not recognized.",
  "suggestion": "Choose one of: safari, chrome, firefox, edge, random, none.",
  "example": "bs fetch https://example.com --impersonate chrome"
}
```

### 任意のローカル AI サイドカーフック (`Vision, OCR & Embeddings`)

`bs-core` は **Vision, OCR & Embeddings** ワークフロー向けに、純 Rust・C FFI ゼロのサイドカーフック (`local_ai`) を備えています:

- **`compact_extract`** — 階層スライシング (`low`: 2–4 層、`medium`: 10–16 層、`high`: 20 層) による抽出・密ベクトル埋め込み・ルーティング。
- **`ocr_mobile`** — モバイル向け ONNX OCR パック（`low` では軽量 OCR）。
- **`vision_model`** — ビジョン OCR とシーンキャプション（`high` で有効）。

ローカル AI は既定で `tier = "off"` であり、**同梱モデル重みゼロ**、**自動ダウンロードゼロ**、**C FFI ゼロ**です。無効または未配置の場合は `LocalAiOutcome::Fallback` を返し、純 Rust の `bs-extract` / `BM25F` パイプラインでそのまま動作します。設定キーは [設定ガイド](../../../docs/config.md) を参照してください。

### キーレス運用の現実的な境界

`bs fetch` は実ブラウザエンジンで完全な SPA を実行するわけではなく、対話型 CAPTCHA やペイウォール付きログインを回避することもしません。フル DOM 実行やログインセッションが必要なサイトでは、MCP で外部 CDP エンドポイントを指定する (`bs mcp --cdp-url ws://...`) か、対応範囲で明示的に Cookie を渡してください。

### よくある質問 (FAQ)

**`bs fetch` は Chromium や Playwright をインストールしますか？**
いいえ。Rust ネイティブの TLS 偽装と組み込みのオフライン QuickJS ソルバーのみを使用します。

**MCP で非常に長いページをコンテキストを溢れさせずに読む方法は？**
`offset: 0` で `fetch` を呼び出してください。各応答は最大 40,000 文字で、5 分間有効な LRU キャッシュから続きを読むための次の `offset` が返されます。

**`--raw` は何を変更しますか？**
Markdown ネゴシエーションとヒューリスティックな本文整理をスキップし、加工前の抽出結果を返します。

[ドキュメント一覧に戻る](../../../docs/README.md)。
