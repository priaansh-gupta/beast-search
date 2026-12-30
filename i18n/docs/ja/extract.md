# Beast Search `extract`: HTTP リクエストとファイル抽出

> <!-- v0.5.0-sync -->**`v0.5.0` 同期メモ:** MSRV `1.101`・`14` 純粋 safe-Rust クレート・`bs_run` 単一ツール MCP（`53` 正規アクション、`markets` #53）・`1` 統合スキル + `7` リファレンス・`5,099` Rust / `5,170` 合計テストに対応。最新の英語正本は [docs/README.md](../../../docs/README.md) を参照してください。

`bs extract` はカスタムヘッダー・ボディ・Cookie を付けた HTTP `get` / `post` / `put` / `delete` リクエストを送信し、抽出した内容をファイルへ保存します。出力ファイルの拡張子 (`.md`、`.txt`、`.html`、`.json`) に応じて形式が自動選択されます。

## パート 1 — 製品概要

自動化ワークフローでは、単純なページ閲覧だけでは足りないことがよくあります。ペイロード付きのリクエストを送ったり、ヘッダーやセッション Cookie を添付したり、ページの特定セクションだけを切り出してディスクに保存したりする作業が必要です。

Beast Search は柔軟なリクエスト処理と高速な構造化抽出を 1 つのツールに統合しています。脆いシェルスクリプトや即席パーサーをつなぎ合わせる代わりに、リクエスト送信・対象抽出・整形済みファイル保存を一貫して実行できます。

主な利用者:

- **自動化エンジニア**: 認可済みエンドポイントのテストやクリーンなスナップショット取得を確実に行いたい方。
- **データアナリスト**: 壊れやすい正規表現なしで Web ページから構造化データを抽出したい方。
- **CI パイプライン**: 余計なランタイム依存なしで再現性のあるフィクスチャを素早く保存したい方。

---

## パート 2 — 技術リファレンス

### アーキテクチャ図

```mermaid
flowchart LR
    REQ["メソッド + URL + ヘッダー/ボディ/Cookie"] --> SSRF["SSRF ガード (bs-core)"]
    SSRF --> HTTP["ステルス HTTP クライアント (--impersonate)"]
    HTTP --> SEL["bs-extract (main_only / CSS / regex)"]
    SEL --> AI{"任意の local_ai サイドカー？"}
    AI -- "オフ (既定) / 未設定" --> FMT["拡張子別フォーマット (.md/.txt/.html/.json)"]
    AI -- "設定済み" --> SC["compact_extract / ocr_mobile / vision_model"]
    SC --> FMT
    FMT --> FILE["ディスク上の出力ファイル"]
```

### CLI 構文とフラグ

```bash
bs extract <get|post|put|delete> <URL> <OUT_FILE> \
  [-s|--css-selector <SELECTOR>] [--main-only <true|false>] \
  [-H|--header "Key: Value"] [-d|--data <BODY>] [-j|--json <JSON_BODY>] \
  [--cookies "k=v; ..."] [--impersonate <PROFILE>] [--timeout <SECS>]
```

| フラグ | デフォルト | 説明 |
| --- | --- | --- |
| `<METHOD>` | 必須 | HTTP メソッド (`get`、`post`、`put`、`delete`)。 |
| `<URL>` | 必須 | 対象 `http://` または `https://` URL。 |
| `<OUT_FILE>` | 必須 | 出力ファイルパス。拡張子 (`.md`、`.txt`、`.html`、`.json`) で形式を選択。 |
| `-s`, `--css-selector <SEL>` | なし | 任意の CSS セレクタフィルタ。 |
| `--main-only <BOOL>` | `true` | 主要コンテンツ／記事本文のみを保持。 |
| `-H`, `--header <HDR>` | なし | 追加の `"Key: Value"` リクエストヘッダー（複数指定可）。 |
| `-d`, `--data <STR>` | なし | `post` / `put` 用の文字列ボディ。 |
| `-j`, `--json <JSON>` | なし | `post` / `put` 用の JSON ボディ。 |
| `--cookies <STR>` | なし | Cookie ヘッダー文字列 (`"name1=val1; name2=val2"`)。 |
| `--impersonate <PROF>` | `safari` | ブラウザ TLS 偽装プロファイル。 |
| `--timeout <SECS>` | `30` | リクエストタイムアウト（秒）。 |

注記: `bs extract` の `--timeout` は秒単位、`bs fetch` の `--timeout` はミリ秒単位です。

### MCP ツールと JSON 例

MCP (`full`、`discover`、`custom` モード) では、`extract` ツールは GET リクエストを実行し、メモリ上で CSS セレクタおよび正規表現マッチを行います（ファイル書き込みではなくテキストを返却）。

```json
{
  "name": "extract",
  "arguments": {
    "url": "https://example.com/pricing",
    "format": "markdown",
    "css_selector": "main table",
    "main_content_only": true
  }
}
```

出力例 (`regex` 使用時):

```text
Starter: $0/month
Pro: $19/month
```

その他の MCP `extract` パラメータ: `regex`、`raw`、`outline`、`no_links`、`max_chars`。

### `config.toml` 設定項目

```toml
[features.fetch]
enabled = true
extract = true
```

### キャッシュ、レート制限、自己修復エラー

- `bs extract` と MCP の `extract` ツールは、ヘッダー・メソッド・セレクタ・正規表現が呼び出しごとに変化し得るため、`PageCache` を参照せず常にライブ実行します。
- SSRF 保護により、ループバック、プライベート、リンクローカル、クラウドメタデータアドレスへのリクエストはブロックされます。

自己修復エラーエンベロープ例:

```json
{
  "error": "invalid URL",
  "why": "extract requires a valid http:// or https:// URL.",
  "suggestion": "Include the scheme and hostname before the output file path.",
  "example": "bs extract get https://example.com page.md"
}
```

### 任意のローカル AI サイドカーフック (`Vision, OCR & Embeddings`)

ローカルのビジョンモデルによる Web 抽出サイドカーを利用するチーム向けに、`bs-core` は純 Rust の JSON-over-stdio フックを公開しています:

- **`compact_extract`** (抽出 / 埋め込み / ルーティング)
- **`ocr_mobile`** (専用 OCR)
- **`vision_model`** (`tier = "high"` 時のビジョン OCR およびシーンキャプション)

すべてのフックは既定で **`off`**（同梱重みゼロ、C FFI ゼロ、自動ダウンロードゼロ）です。未配置または無効時は `LocalAiOutcome::Fallback` を返し、純 Rust の `bs-extract` / `BM25F` へ安全にフォールバックします。[設定ガイド](../../../docs/config.md) を参照してください。

### キーレス運用の現実的な境界

`bs extract` は公開エンドポイント向けに API キーを必要としません。クライアントサイド JavaScript フレームワークを実行して空の HTML をハイドレーションすることはなく、認可済みヘッダーや Cookie を渡さない限りログインウォールを回避しません。

### よくある質問 (FAQ)

**`bs extract` は保存形式をどのように決めますか？**
`<OUT_FILE>` の拡張子 (`.md`、`.txt`、`.html`、`.json`) から自動決定します。

**CLI から JSON ボディ付き POST リクエストを送れますか？**
はい。`bs extract post https://httpbin.org/post out.json -j '{"hello":"world"}'` のように実行できます。

**MCP の `extract` ツールはディスクにファイルを書き込みますか？**
いいえ。抽出したテキストを呼び出し元へ直接返し、`css_selector` に加えて `regex` マッチにも対応します。

[ドキュメント一覧に戻る](../../../docs/README.md)。
