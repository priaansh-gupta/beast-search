# ローカルファイル検索・読み取り専用ファイル解析・AI セッション検索 (`bs local`)

> <!-- v0.5.0-sync -->**`v0.5.0` 同期メモ:** MSRV `1.101`・`14` 純粋 safe-Rust クレート・`bs_run` 単一ツール MCP（`53` 正規アクション、`markets` #53）・`1` 統合スキル + `7` リファレンス・`5,099` Rust / `5,170` 合計テストに対応。最新の英語正本は [docs/README.md](../../../docs/README.md) を参照してください。

`bs local`（別名 `bs find` / `bs files`）は、あいまいパス検索・Tantivy BM25 本文検索・ハイブリッド検索でローカルプロジェクトを検索し、許可ディレクトリの変更を監視し、9 プロバイダーのローカル AI コーディングセッションログを検索し、**100% 読み取り専用のファイルインテリジェンス**（`--props`、`--all-drives`、`--list-archive`、`--duplicates`、`--scan`、`--check-scanners`）を提供します。フェイルクローズの `allow_local_roots` 許可リストを強制し、`.git`・`.ssh`・`.env*`・認証情報ファイルなどの機密パスをブロックします。

## パート 1 — 製品概要

PC の中のメモや設定、偽装されたファイル、忘れていたデバッグセッションを探すために、ホームディレクトリをクラウドにアップロードしたり重い常駐インデクサーを動かしたりする必要はありません。

Beast Search は、許可したフォルダを明示するまで完全にロックされた高速・読み取り専用のローカルファイル解析を提供します。有効化すれば、ファイル名・本文検索、解凍なしのアーカイブ中身確認、重複ファイル検出、安全チェック、過去の AI アシスタントセッションの振り返りまで、破壊的操作ゼロで実行できます。

主な利用者:

- **開発者**: クラウドインデックスなしでコード・メモ・過去の AI コーディングセッションを検索したい方。
- **セキュリティ意識の高いユーザー**: 重複ファイル・偽装ファイル種別・不審な内容をローカルで確認したい方。
- **リサーチャー・パワーユーザー**: 読み取り専用を保ったままローカルアーカイブを検索可能にしたい方。

---

## パート 2 — 技術リファレンス

### アーキテクチャ図

```mermaid
flowchart LR
    A["bs local / find / files (CLI / MCP)"] --> B{"サブモード"}
    B -- "--sessions" --> C["セッション検出 (9 プロバイダー)"]
    C --> D["機密パスフィルタ"]
    D --> E["あいまい / スニペットランカー (<=8 MiB/file)"]
    B -- "intel flags" --> INTEL["読み取り専用インテル (bs-local::intel)"]
    INTEL --> IP["--props (SHA-256 + MIME spoof)"]
    INTEL --> IA["--all-drives / --list-archive / --duplicates"]
    INTEL --> IS["--scan (YARA-like + git badge) / --check-scanners"]
    B -- "search / --watch" --> F["SecurityPolicy (fail-closed allow_local_roots)"]
    F --> G{"拒否対象 (.git/.ssh/keys)？"}
    G -- はい --> H["LocalError::SensitivePathDenied"]
    G -- いいえ --> I{"--watch？"}
    I -- はい --> J["LocalWatcher (ライブイベント)"]
    I -- いいえ --> K["Fuzzy / Tantivy BM25 / Hybrid"]
    E --> O["テキストまたは JSON 出力"]
    IP --> O
    IA --> O
    IS --> O
    J --> O
    K --> O
```

### CLI 構文とフラグ

```text
bs local [OPTIONS] [QUERY]
```

| フラグ / 引数 | デフォルト | 説明 |
| --- | --- | --- |
| `[QUERY]` | `--watch` / `--sessions` 以外は必須 | 検索クエリ文字列。 |
| `--sessions` | `false` | ローカル AI コーディングセッションログを検索 (`claude`、`claude-desktop`、`codex`、`cursor`、`antigravity`、`pi`、`prime-agent`、`aistudio`、`gemini-cli`)。 |
| `--allow-local-root <PATH>` | `config.toml` | 許可ルートディレクトリ（複数指定可、別名: `--root`、`--path`）。 |
| `--watch` | `false` | 許可ルート内のファイル変更イベントを `Ctrl+C` までストリーム出力。 |
| `--mode <MODE>` | `hybrid` | 検索モード: `fuzzy` (`path`)、`bm25` (`content`)、`hybrid`。 |
| `--limit <N>` | `25` | 返す結果件数の上限。 |
| `--props <PATH>` | なし | 読み取り専用の拡張プロパティ: ISO-8601 UTC タイムスタンプ、フラグ、SHA-256 (`<=64 MiB`)、UTF-8 プレビュー (`2 KiB`)、マジックバイトによる MIME 偽装検出。 |
| `--all-drives` | `false` | マウント済みドライブ一覧を表示。 |
| `--list-archive <PATH>` | なし | `.zip`・`.tar`・`.tar.gz` の読み取り専用一覧表示（解凍なし、`zip-slip`・絶対パス・ドライブ文字・NULL バイトを警告）。 |
| `--duplicates` | `false` | サイズ単位でグルーピングし、衝突した場合のみストリーミング SHA-256 を計算する重複検出。 |
| `--scan <PATH>` | なし | YARA 風ルールと git ステータスバッジ付きの純 Rust ヒューリスティック／シグネチャスキャン（**アップロード・実行は一切しません**）。 |
| `--check-scanners` | `false` | インストール済みローカル AV スキャナーの存在確認のみ（実行しません）。 |
| `--json` | `false` | 整形テキストの代わりに構造化 JSON を出力。 |

よく使う例:

```bash
# カレントリポジトリ内のハイブリッド（パス + BM25 本文）検索
bs local "Cargo.toml" --root . --json

# 2 つの許可ルートをまたぐ BM25 本文検索
bs local "SlidingWindowCounter" --allow-local-root ./crates --allow-local-root ./docs --mode bm25

# あいまいパス検索
bs local "install_mcp" --root ./crates --mode fuzzy --limit 10

# ローカル AI コーディングセッションログを検索
bs local "mcp_mode" --sessions --json

# 許可ルート内の変更をリアルタイム監視 (JSONL イベント)
bs local --watch --root ./crates --json
```

### MCP ツール呼び出しと出力

ツール名: `local`（`--mode full`、`--mode discover`、`--mode custom --tools local` で利用可能）。`config.toml` の `allow_local_roots` を使用します。

`tools/call` リクエスト例:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": {
    "name": "local",
    "arguments": {
      "query": "SlidingWindowCounter",
      "mode": "hybrid",
      "limit": 5
    }
  }
}
```

JSON 出力構造例 (`bs local --json`):

```json
{
  "path_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 82
    }
  ],
  "content_hits": [
    {
      "path": "./crates/bs-mcp/src/http.rs",
      "score": 6.42,
      "snippet": "pub struct SlidingWindowCounter",
      "modified_unix": 1734758400
    }
  ],
  "warnings": []
}
```

### `config.toml` 設定項目

最小権限とプライバシーのため、既定では `features.local.*` はすべて `false` です:

```toml
allow_local_roots = []

[features.local]
enabled = false
watch = false
ai_sessions = false
```

`bs config set` で更新できます:

```bash
bs config set allow_local_roots "/path/to/repo"
bs config set features.local.enabled true
bs config set features.local.watch true
bs config set features.local.ai_sessions true
```

### キャッシュ、上限、セキュリティルール

- **フェイルクローズのルート制御:** `allow_local_roots` が空かつ `--allow-local-root` / `--root` / `--path` 未指定の場合、`SecurityPolicy` は `RootNotAllowed` で通常ファイル検索を拒否します。
- **機密パス拒否リスト:** `.git`、`.ssh`、`.gnupg`、`.aws`、`.kube`、`.azure` のディレクトリ、`.netrc`、`.npmrc`、`.pypirc`、`.htpasswd`、`credentials`、`credentials.json`、`secrets.json`、`secrets.yaml`、`secrets.yml`、`id_rsa`、`id_ed25519`、`id_ecdsa`、`id_dsa`、`authorized_keys`、`known_hosts` のファイル、および `.pem`、`.key`、`.p12`、`.pfx`、`.kdbx` 拡張子を無条件でブロックします。
- **シンボリックリンク脱出防止:** 包含判定の前にパスを正規化し、Windows ドライブ文字の大文字小文字・verbatim (`\\?\`)・UNC プレフィックスも正規化します。
- **インデックス上限:** Tantivy BM25 はバイナリファイルをスキップし、対象ファイルを `2 MiB` (`DEFAULT_MAX_INDEX_FILE_BYTES`) まで、クエリ長を `2,048` 文字までに制限します。
- **セッションログ上限:** `--sessions` は最大 `20,000` ファイル・深さ `12`・1 ファイル `8 MiB` までを走査し、非致命的な警告を最大 `500` 件保持します。
- **自己修復エラー例:** クエリ・`--sessions`・`--watch` のいずれも指定せず `bs local` を実行すると明確なエラーを返します:

```text
Error: bs local requires <query> or --sessions / --watch
```

### キーレス運用の現実的な境界

- `bs local` は API キーもネットワーク通信も不要で 100% ローカル動作します。
- 外部 `local_ai` バックエンドを明示設定しない限り、スキャン PDF や画像の OCR は行いません (`local_ai.tier` の既定値は `off`)。
- バイナリファイル、`2 MiB` 超のファイル、機密ドットファイルはインデックスせずスキップします。

### よくある質問 (FAQ)

**`bs local` はデフォルトでホームディレクトリ全体をスキャンしますか？**
いいえ。既定では `features.local.enabled = false` かつ `allow_local_roots = []` のため、`--root` / `--allow-local-root` の明示指定か `config.toml` への登録が必要です。

**`--sessions` はどの AI コーディングアシスタントを検索しますか？**
<!-- sanitize:comparison-start -->
Claude Code (`~/.claude/projects`)、Claude Desktop、OpenAI Codex (`~/.codex/sessions`)、Cursor、Antigravity (`~/.gemini/antigravity/brain`)、Pi、Prime Agent、Google AI Studio、Gemini CLI のローカルログを検索します。
<!-- sanitize:comparison-end -->

**MCP 内から `bs local` を実行できますか？**
はい。ただし `config.toml` の `allow_local_roots` に許可ディレクトリを追加し、`full`・`discover`・`custom` モードで `local` ツールを有効にしておく必要があります。

## 読み取り専用ファイルインテリジェンス (`bs find` / `bs files`)

あいまい/BM25 検索・`--watch`・`--sessions` に加え、`bs-local::intel` はサイレントな破壊的操作ゼロの **100% 読み取り専用** ファイル解析を提供します:

- **拡張プロパティ (`--props`):** タイムスタンプ (ISO-8601 UTC)、フラグ、ストリーミング SHA-256 (`64 MiB` 上限)、UTF-8 クイックプレビュー (`2 KiB`)、**マジックバイト MIME 偽装検出** (`check_extension_spoof` が偽装された PE/ELF/スクリプトを警告)。
- **マルチドライブ列挙 (`--all-drives`):** ホストにマウントされたドライブを一覧表示。
- **アーカイブ内容一覧 (`--list-archive`):** `.zip`・`.tar`・`.tar.gz` をディスクへ展開せずに一覧表示 (`zip-slip`、絶対パス、Windows ドライブ接頭辞、NULL バイトを検出)。
- **重複ファイル検出 (`--duplicates`):** サイズで分類し、衝突したファイルのみストリーミング SHA-256 で確認。
- **ローカル脅威・シグネチャスキャン (`--scan` & `--check-scanners`):** YARA 風カスタムルール付き純 Rust スキャナー、git ステータスバッジ、インストール済み AV バイナリの存在確認（**アップロードや自動実行は一切しません**）。
- **安全ゲート:** 将来的な変更系操作には明示的な `FileActionPlan` と二重確認 `ActionConfirmToken` が必須です。

```bash
# メタデータ、SHA-256、マジックバイト MIME 偽装チェック
bs local --props ./suspicious.pdf --json

# マウント済みドライブ一覧（読み取り専用）
bs local --all-drives --json

# 展開せずにアーカイブ内を検査
bs local --list-archive ./bundle.tar.gz

# 許可ルート内の重複ファイル検出
bs local --duplicates --root ./docs --json

# 純 Rust ヒューリスティック／YARA 風スキャン + ローカル AV 確認
bs local --scan ./download.bin --json
bs local --check-scanners
```

[ドキュメント一覧に戻る](../../../docs/README.md)。
