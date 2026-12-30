# Beast Search `search` / `search-batch`: API キー不要の Web メタ検索

> <!-- v0.5.0-sync -->**`v0.5.0` 同期メモ:** MSRV `1.101`・`14` 純粋 safe-Rust クレート・`bs_run` 単一ツール MCP（`53` 正規アクション、`markets` #53）・`1` 統合スキル + `7` リファレンス・`5,099` Rust / `5,170` 合計テストに対応。最新の英語正本は [docs/README.md](../../../docs/README.md) を参照してください。

`bs search` は複数の公開検索エンジンを並列に横断検索し、API キー不要で重複を排除したタイトル・URL・スニペットを返します。`bs search-batch` は最大 5 件のクエリを順次実行し、クエリごとの重複排除済み結果を 1 回の呼び出しで返します。

## パート 1 — 製品概要

ターミナルや AI アシスタントから信頼できる Web リンクを取得しようとすると、通常は有料の検索 API キーを登録し、月間クォータを管理し、認証情報をローテーションする必要があります。1 つの検索エンジンがレート制限にかかったり結果が薄かったりすると、スクリプトやエージェントの処理が止まってしまいます。

`bs search` は、1 つの高速なバイナリで API キー不要を実現するオープンソースの Web 検索ツールです。1 回質問するだけで複数の公開エンジンに同時問い合わせを行い、重複リンクを統合して、高精度・低レイテンシでクリーンなテキストまたは構造化データを返します。

**主な利用者:**
- **開発者**: ターミナルから最新のドキュメント、リリースノート、ライブラリのリファレンスを即座に確認したい方。
- **リサーチャー・アナリスト**: ブラウザのタブを大量に開かずに、バッチ検索で複数の観点を素早く調べたい方。
- **AI エージェント・自動化フロー**: 有料検索 API のクォータなしで、最新かつ重複のない Web リンクを回答根拠にしたい方。

---

## パート 2 — 技術リファレンス

### アーキテクチャ図

```mermaid
flowchart LR
    Q["クエリ (1..=5)"] --> CLI["bs search / search-batch"]
    Q --> MCP["MCP ツール: search / search_batch"]
    CLI --> ENG["MetaSearchEngine (並列エンジン)"]
    MCP --> ENG
    ENG --> COOLDOWN["エンジン別クールダウン・再試行ガード"]
    COOLDOWN --> DEDUP["重複排除・RRF ランク付け"]
    DEDUP --> FMT["テキスト (500 文字スニペット) または JSON"]
```

### CLI 構文とフラグ

`bs search`:

```bash
bs search <QUERY> [--limit <1..=20>] [--json]
```

| フラグ | デフォルト | 説明 |
| --- | --- | --- |
| `<QUERY>` | 必須 | 検索クエリ文字列。 |
| `--limit <N>` | `8` | 取得する最大件数 (`1..=20`)。 |
| `--json` | `false` | プレーンテキストの代わりに構造化 JSON を出力。 |

`bs search-batch`:

```bash
bs search-batch <QUERY_1> [QUERY_2 ... QUERY_5] [--limit <1..=20>] [--json]
```

| フラグ | デフォルト | 説明 |
| --- | --- | --- |
| `<QUERIES>` | 必須 | 1〜5 件の検索クエリ (`1..=5`)。 |
| `--limit <N>` | `8` | クエリごとの最大件数 (`1..=20`)。 |
| `--json` | `false` | プレーンテキストの代わりに構造化 JSON を出力。 |

グローバル圧縮フラグ (`--text-only`、`--max-chars`、`--budget-tokens`) もプレーンテキスト出力に適用されます。

### 入力形式

- 通常のキーワード検索: `bs search "tokio select cancel safety"`
- 標準構文によるドメイン限定: `bs search "async trait site:docs.rs"`
- MCP の `scope` パラメータ: `scope` がホスト名形式（例: `docs.rs`）の場合、Beast Search が自動的に `site:docs.rs` をクエリに付与します。
- 未対応の bang 構文 (`!!`) は、不正なクエリを外部に送らず明確なエラーで即座に拒否されます。

### MCP ツールと JSON 例

`search` はすべての MCP モード (`lean`、`discover`、`full`、`custom`) で有効です。`search_batch` は `full`、`discover`、または `custom` で明示指定された場合に利用できます。

`search` の呼び出し例:

```json
{
  "name": "search",
  "arguments": {
    "query": "rust clap derive subcommand",
    "limit": 5,
    "scope": "docs.rs"
  }
}
```

出力例（MCP ツールが返すプレーンテキスト）:

```text
1. clap - Rust
   https://docs.rs/clap/latest/clap/
   A simple to use, efficient, and full-featured Command Line Argument Parser.

2. Subcommand in clap - Rust
   https://docs.rs/clap/latest/clap/trait.Subcommand.html
   Parse a sub-command into a user-defined enum.
```

`search_batch` の呼び出し例:

```json
{
  "name": "search_batch",
  "arguments": {
    "queries": ["rust serde_json value", "rust toml crate docs"],
    "limit": 5
  }
}
```

### `config.toml` 設定項目

```toml
[features.search]
enabled = true      # Enable bs search
batch = true        # Enable bs search-batch
safe_search = false # Prefer safe-search filtering when supported by engines
```

CLI からの更新:

```bash
bs config set features.search.safe_search true
```

### キャッシュ、レート制限、自己修復エラー

- 検索結果は `1..=20` 件に制限され (`DEFAULT_LIMIT = 8`、`MAX_LIMIT = 20`)、`search_batch` は 1 回あたり最大 `5` クエリを受け付けます (`MAX_BATCH_QUERIES = 5`)。
- スニペットは AI のコンテキストウィンドウに収まるよう `500` 文字に圧縮・切り詰められます (`MAX_SNIPPET = 500`)。
- 一部の検索エンジンが失敗しても他のエンジンは処理を継続します。全エンジンで結果が 0 件の場合、失敗したエンジンと理由を報告します。

自己修復エラーエンベロープ例 (`--json`):

```json
{
  "error": "empty search query",
  "why": "search requires a non-empty query string.",
  "suggestion": "Pass a keyword or phrase after `bs search`.",
  "example": "bs search \"rust async runtime\" --limit 5"
}
```

### キーレス運用の現実的な境界

`bs search` は API キーなしで公開検索エンドポイントへ問い合わせるため、共有 IP が一時的にレート制限されたり、絞り込みすぎたクエリで 0 件が返ったりすることがあります。`bs search-batch` は控えめに（最大 5 クエリ）使用し、`bs fetch` と組み合わせて一次ページを直接読み込んでください。

### よくある質問 (FAQ)

**`bs search` に Google、Bing、Brave の API キーは必要ですか？**
いいえ。API キーやアカウント登録なしで複数の公開エンジンを並列に検索します。

**`bs search-batch` では一度に何件のクエリを実行できますか？**
1 コマンドあたり最大 5 クエリで、各クエリにつき 1〜20 件の結果を返します。

**特定のサイトだけに結果を絞るにはどうすればよいですか？**
CLI クエリで `site:example.com` を使うか、MCP の `search` ツールに `"scope": "example.com"` を渡してください。

[ドキュメント一覧に戻る](../../../docs/README.md)。
