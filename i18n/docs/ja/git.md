# Git インテリジェンス (`bs git`)

> <!-- v0.5.0-sync -->**`v0.5.0` 同期メモ:** MSRV `1.101`・`14` 純粋 safe-Rust クレート・`bs_run` 単一ツール MCP（`53` 正規アクション、`markets` #53）・`1` 統合スキル + `7` リファレンス・`5,099` Rust / `5,170` 合計テストに対応。最新の英語正本は [docs/README.md](../../../docs/README.md) を参照してください。

`bs git` は、API キー不要・マルチフォージ対応の **Git インテリジェンス** CLI 兼 **`codebase pagerank architecture map rust cli`** です。公開リポジトリやローカルディレクトリから、LLM 向けダイジェスト (`--ingest`、`--compress`)、Mermaid モジュール図 (`--diagram`)、モジュール Wiki (`--wiki`)、4 層 Personalized PageRank アーキテクチャマップ (`--arch`)、容量見積もり付き純 Rust システム設計 ADR (`--advise`) を生成します。

[ドキュメント一覧](../../../docs/README.md) · [ドキュメント検索](../../../docs/docs.md) · [パッケージ](../../../docs/pkg.md)

## パート 1 — 製品概要

見慣れないコードベースを読むときは、フォルダをクリックして回り、入れ子のファイルを開き、どのモジュールが何を import しているかを推測するのに 1 時間近くかかるものです。AI アシスタントにライブラリの解説や設計図、ADR の下書きを頼むためにファイルを手動で貼り付けると、コンテキストを浪費し全体像も見落としがちです。

Beast Search はローカルでも公開リポジトリでも数秒で端的なダイジェストへ変換します。主要シンボルとレイヤーのランク付きマップを作ったり、ストレージ・キャッシュ・スケーリングのトレードオフと図を含む実用的な ADR を素早く起草したりできます。

主な利用者:

- **エンジニア**: 手作業で探索し続けずに、未知のライブラリや OSS に素早くオンボーディングしたい方。
- **アーキテクト・テックリード**: 明確な設計記録とトレードオフを迅速に作成したい方。
- **AI コーディングエージェント**: ファイル全文を詰め込まずに大規模リポジトリをコンパクトに把握したい方。

---

## パート 2 — 技術リファレンス

### アーキテクチャ

```mermaid
flowchart LR
    Input["対象 (owner/repo, Multi-Forge URL, ローカルパス, クエリ)"] --> Dispatch["CLI: bs git / MCP: git"]
    Dispatch -->|"ingest / diagram / wiki"| Loader["リポジトリローダー (アーカイブ or ローカル FS)"]
    Dispatch -->|"--arch"| PPR["4 層 Personalized PageRank (alpha=0.85, 25 iters)"]
    Dispatch -->|"--advise"| Adv["純 Rust システム設計アドバイザー (ADR + Sizing + Mermaid)"]
    Dispatch -->|"--search / --awesome"| Reg["レジストリ検索 (GitHub, crates.io, npm, PyPI)"]
    Loader --> Parse["AST / Import スキャナー & フィルタ"]
    Parse --> OutDigest["LLM ダイジェスト (--compress)"]
    Parse --> OutDiag["Mermaid モジュール図"]
    Parse --> OutWiki["モジュール Wiki & llms.txt"]
    PPR --> OutArch["スケルトン化シンボルマップ (--budget-tokens)"]
    Adv --> OutAdv["1 ページ ADR + CAP/PACELC + flowchart LR"]
    Reg --> OutList["ランク付き結果 (テキストまたは --json)"]
```

### CLI 構文とフラグ

```text
bs git <target> [target_arg] [OPTIONS]
```

| フラグ | デフォルト | 用途 |
| :--- | :--- | :--- |
| `<target>` | 必須 | リポジトリ (`owner/repo`)、URL（マルチフォージ）、ローカルパス、またはアクション別名 (`search`、`ingest`、`diagram`、`wiki`)。 |
| `[target_arg]` | なし | アクション別名使用時の対象引数（例: `bs git search tokio`）。 |
| `--ingest` | 既定モード | リポジトリを LLM 向けダイジェストとして取り込む。 |
| `--compress` | `false` | コメントと空行を削除してダイジェストサイズを圧縮。 |
| `--diagram` | `false` | Mermaid 形式のモジュール/依存図を生成。 |
| `--wiki` | `false` | モジュール Wiki と `llms.txt` インデックスを生成。 |
| `--arch` | `false` | 4 層 Personalized PageRank シンボルマップ (`alpha=0.85`、import/def/ref エッジで 25 反復) を生成し、スケルトン化とトークン上限での末尾刈り込みを適用。 |
| `--budget-tokens <N>` | なし | トークン予算の上限（特に `--arch` と `--ingest` で有効）。 |
| `--advise` | `false` | ストレージ/API/キャッシュ/キューのトレードオフ、CAP/PACELC 方針、障害モード、QPS/ストレージ/egress 容量見積もり、Mermaid `flowchart LR` を含む 1 ページ ADR を出力。 |
| `--search <ecosystem>` | なし | パッケージレジストリ検索 (`github`、`crates`、`npm`、`pypi`)。 |
| `--awesome` | `false` | 厳選 `awesome-*` リポジトリを検索。 |
| `--branch <ref>` | デフォルトブランチ | 任意のブランチまたは git ref。 |
| `--subpath <dir>` | リポジトリルート | リポジトリ内の任意サブパスフィルタ。 |
| `--limit <n>` | `10` | 検索結果の上限件数。 |
| `--json` | `false` | 構造化 JSON を出力。 |

### 使用例

```bash
bs git BurntSushi/ripgrep
bs git ingest BurntSushi/ripgrep --compress --subpath crates/regex
bs git diagram https://github.com/tokio-rs/tokio --branch tokio-1.x
bs git wiki ./my-local-repo
bs git ./my-local-repo --arch --budget-tokens 4000
bs git "multi-tenant webhook queue 10k qps" --advise
bs git search "async runtime" --search crates --limit 5
bs git --awesome rust
```

### MCP ツール

ツール名: `git`（`full`・`custom`・`discover` モードで利用可能。**39 ツール** の `full` カタログの一部）。

**リクエスト:**

```json
{
  "name": "git",
  "arguments": {
    "action": "diagram",
    "target": "BurntSushi/ripgrep",
    "compress": true,
    "limit": 10
  }
}
```

**レスポンス例（抜粋）:**

```json
{
  "target": "BurntSushi/ripgrep",
  "action": "diagram",
  "format": "mermaid",
  "content": "flowchart TD\n  rg[\"crates/core\"] --> grep[\"crates/grep\"]"
}
```

### `config.toml` 設定項目

```toml
mcp_mode = "custom"
enabled_tools = ["search", "fetch", "git"]

[output]
json = false
lean = true
ansi = true
```

### キャッシュ、レート制限、自己修復エラー

- 公開フォージのエンドポイントは IP ごとに匿名レート制限を適用します。リモート読み込みを小さく保つには `--subpath` と `--compress` を使い、ローカルにチェックアウトがある場合はローカルパスを渡してください。
- 不明なアクションや不正なターゲットでは `ErrorEnvelope` を出力します:

```json
{
  "error": "config",
  "message": "Invalid target or unsupported ecosystem",
  "retry_example": "bs git search tokio --search crates --limit 5",
  "hint": "Pass owner/repo, a valid http(s) URL, a local path, or use --search github|crates|npm|pypi."
}
```

### キーレス境界

- 公開リポジトリおよび公開レジストリ検索 (`github`、`crates`、`npm`、`pypi`) は API キー不要で動作します。
- 非公開リポジトリへリモートアクセスすることはありません。ファイルシステムパスを渡してローカルで解析してください。
- 匿名 API トラフィックが集中すると、リセットウィンドウが過ぎるまで一時的に HTTP 403/429 が発生する場合があります。

### よくある質問 (FAQ)

**非公開のローカルリポジトリで `bs git` を実行できますか？**
はい。`bs git ./private-service --arch --budget-tokens 4000` のようにローカルディレクトリパスを渡せば、処理はすべてローカルで完結します。

**`--compress` はコードの動作や識別子を変更しますか？**
いいえ。構文構造を保ったままコメントと不要な空行だけを削除し、トークン消費量を減らします。

[ドキュメント一覧](../../../docs/README.md)
