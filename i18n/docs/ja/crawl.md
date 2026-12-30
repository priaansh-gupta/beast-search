# Beast Search `crawl`: チェックポイント再開対応の制限付きサイトクローラー

> <!-- v0.5.0-sync -->**`v0.5.0` 同期メモ:** MSRV `1.101`・`14` 純粋 safe-Rust クレート・`bs_run` 単一ツール MCP（`53` 正規アクション、`markets` #53）・`1` 統合スキル + `7` リファレンス・`5,099` Rust / `5,170` 合計テストに対応。最新の英語正本は [docs/README.md](../../../docs/README.md) を参照してください。

`bs crawl` は、メモリ上限・並列ワーカー・自動スロットリング・任意の `redb` チェックポイント（一時停止・再開）を備え、シード URL からサイトを巡回します。取得したページは JSONL、CSV、または Markdown としてエクスポートできます。

## パート 1 — 製品概要

ドキュメントサイトやナレッジベースを 1 ページずつ保存するのは手間がかかり、単純な再帰スクリプトではメモリを使い切ったり相手サーバーに負荷をかけたりしてしまいます。数百ページの途中で止まったとき、最初からやり直すのは時間と帯域の無駄です。

Beast Search は、手元のマシン上で安全に制御できる制限付きクロール機能を提供します。深さ・最大ページ数・ワーカー数を指定するだけで、許可ドメイン内を礼儀正しく巡回し、閲覧やインデックス化に使いやすい形式で出力できます。チェックポイント機能により、取得済みページを再取得せずに途中から再開できます。

主な利用者:

- **ドキュメントチーム**: 構造化されたナレッジベースをミラーリングし、網羅性を確認したい方。
- **検索・AI エンジニア**: コンテナクラスタを組まずにローカルの検索コーパスを構築したい方。
- **リサーチャー・アナリスト**: ページ単位のクラウド課金なしで特定セクションをきれいにアーカイブしたい方。

---

## パート 2 — 技術リファレンス

### アーキテクチャ図

```mermaid
flowchart LR
    SEED["シード URL"] --> Q["制限付きフロンティアキュー"]
    Q --> ROB["robots.txt・許可ドメインフィルタ"]
    ROB --> W["並列ワーカー (既定 4)"]
    W --> FETCH["bs-core ステルス取得 + AutoThrottle"]
    FETCH --> EXT["bs-extract (任意 CSS セレクタ)"]
    FETCH --> DB["任意の redb チェックポイント (--crawldir)"]
    DB -. "再開" .-> Q
    EXT --> OUT["エクスポート (.jsonl / .csv / .md)"]
```

### CLI 構文とフラグ

```bash
bs crawl <URL> [--depth <N>] [--max-pages <N>] [--concurrency <N>] \
  [--out <PATH>] [--format <jsonl|csv|md>] [--crawldir <DIR>] \
  [--robots] [--allowed-domain <DOMAIN>] [-s|--css-selector <SELECTOR>] [--json]
```

| フラグ | デフォルト | 説明 |
| --- | --- | --- |
| `<URL>` | 必須 | クロール開始地点のシード URL。 |
| `--depth <N>` | `2` | シード URL からの最大リンク深度。 |
| `--max-pages <N>` | `500` | 取得する総ページ数の上限。 |
| `--concurrency <N>` | `4` | 並列クロールワーカー数。 |
| `--out <PATH>` | なし | 出力ファイルパス (`.jsonl`、`.csv`、`.md`)。 |
| `--format <FMT>` | 自動推定 | 出力形式を明示指定 (`jsonl`、`csv`、`md`)。 |
| `--crawldir <DIR>` | なし | 一時停止/再開用の `redb` チェックポイント保存先ディレクトリ。 |
| `--robots` | `false` | `robots.txt` のルールに従う。 |
| `--allowed-domain <DOM>` | シードホスト | クロール対象を許可ドメインに限定（複数指定可）。 |
| `-s`, `--css-selector <SEL>` | なし | ページ抽出範囲を絞る任意の CSS セレクタ。 |
| `--json` | `false` | クロール統計サマリーを JSON で出力。 |

### MCP ツール対応状況

サイトクロールは長時間の処理によって対話型 AI セッションをブロックしないよう、意図的に CLI 専用コマンド (`bs crawl`) としています。MCP で高速に複数ページを扱う場合は、`map` と `fetch_batch`（最大 8 URL）または `batch`（最大 32 DAG ステップ）を組み合わせてください。

### `config.toml` 設定項目

```toml
[features.fetch]
enabled = true
crawl = true
```

### キャッシュ、レート制限、自己修復エラー

- クロール状態は `--crawldir` を指定した場合のみ、そのディレクトリ内の組み込み `redb` データベースに保存されます。
- AutoThrottle がリクエスト間隔を自動調整し、対象ホストへの過剰な負荷を防ぎます。
- `--allowed-domain` で外部サイトへの逸脱を防ぎ、`--robots` で `robots.txt` を遵守します。

自己修復エラーエンベロープ例 (`--json`):

```json
{
  "error": "invalid URL",
  "why": "crawl requires a valid http:// or https:// seed URL.",
  "suggestion": "Provide a full seed URL starting with https:// or http://.",
  "example": "bs crawl https://example.com --depth 2 --max-pages 50 --out site.jsonl"
}
```

### キーレス運用の現実的な境界

`bs crawl` は API キーも外部データベースサーバーも不要です。クライアントサイド JavaScript ルーターを実行するのではなく HTML リンクを解析するため、JS 専用 SPA ではサイトマップに記載がないルートが検出されにくい場合があります。

### よくある質問 (FAQ)

**中断したクロールを再開するにはどうすればよいですか？**
次回実行時に同じ `--crawldir <DIR>` を指定してください。`redb` チェックポイントから完了済み URL を読み込み、残りのキューから再開します。

**どのエクスポート形式に対応していますか？**
`jsonl`、`csv`、`md` に対応しています。`--out` の拡張子から自動推定するか、`--format` で明示指定できます。

**なぜ `crawl` は MCP ツールとして公開されていないのですか？**
数百ページのクロールは数分かかる場合があるためです。MCP セッション内では `map` で URL を列挙し、`fetch_batch` で必要なページだけを取得してください。

[ドキュメント一覧に戻る](../../../docs/README.md)。
