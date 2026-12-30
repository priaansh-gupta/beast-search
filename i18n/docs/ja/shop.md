# ショッピング & 商品検索 (`bs shop`)

> <!-- v0.5.0-sync -->**`v0.5.0` 同期メモ:** MSRV `1.101`・`14` 純粋 safe-Rust クレート・`bs_run` 単一ツール MCP（`53` 正規アクション、`markets` #53）・`1` 統合スキル + `7` リファレンス・`5,099` Rust / `5,170` 合計テストに対応。最新の英語正本は [docs/README.md](../../../docs/README.md) を参照してください。

**ショッピング & 商品検索** (`bs shop`) は、キー不要の商品検索、GTIN/EAN/UPC バーコード解決、クラウドソース価格データの取得、リアルタイム為替換算、航空券・列車の決定論的な比較リンク生成、そして制限付きマーケットプレイスに対する正直な WAF/CAPTCHA 診断を実行します。さらに `bs-extract::commerce` の純 Rust 固定小数点 `Money` パーサーと構造化ストア抽出器を組み合わせて動作します。

[ドキュメント一覧](../../../docs/README.md) · [セール & クーポン](deals.md) · [スマート抽出](extract.md) · [マップ](../../../docs/maps.md) · [ビザ](../../../docs/visas.md)

## パート 1 — 製品概要

国をまたいで価格を比較したり、バーコードをオープンな食品・商品カタログと照合したり、送料や通貨換算を含めて本当に安いかを確かめたりするには、広告だらけの比較サイトやボット対策をくぐり抜ける必要がありました。

`bs shop` は**オープンで検証可能な商取引データ**と**誠実なレポート**を重視します。住宅用プロキシ越しに大手 EC の制限付きページを偽装スクレイピングする代わりに、公開商品カタログ・クラウドソースの価格記録・世界共通のバーコード台帳を照会し、最新レートで通貨を換算し、航空券や列車のクリーンな比較リンクを生成します。制限されたマーケットプレイスが指定された場合は、誤解を招く結果を返さず正直に通知します。

店舗ページを直接読む際にも、丸め誤差のない通貨計算で総額と単価を算出し、新品を再生品や中古品より常に上位に並べます。

**主な利用者:**
- **消費者・価格リサーチャー**: オープンカタログと複数通貨で商品・バーコード・単価を比較したい方。
- **旅行者**: アフィリエイトのノイズなしで航空券や列車の比較リンクを作成したい方。
- **AI エージェント・自動化フロー**: 正確な通貨換算付きで構造化された店舗価格を取得したい方。

---

## パート 2 — 技術リファレンス

### アーキテクチャ (`v0.2.0`)

```mermaid
flowchart LR
    In["クエリ・バーコード・ルート"] --> R["ショップルーター<br/>(bs shop / MCP: shop)"]
    R -->|"--kind product"| OF["Open Food / Products /<br/>Beauty / Pet Food Facts"]
    R -->|"--kind barcode"| BC["Open Facts + Open Prices +<br/>Wikidata wdt:P3962 + optional UPCITEMDB_KEY"]
    R -->|"--kind flights / trains"| TR["決定論的比較リンク<br/>(source_type: comparison_link)"]
    R -->|"制限 URL チェック"| WAF["detect_gated_marketplace<br/>(blocked_waf / captcha_required)"]
    OF --> FX["Frankfurter FX<br/>(24h FileCache, graceful None)"]
    BC --> FX
    FX --> COMM["bs-extract::commerce<br/>(Fixed-point Money, JSON-LD, Shopify, Woo)"]
    TR --> Out["プレーンテキストまたは --json"]
    WAF --> Out
    COMM --> Out
```

### CLI 構文とフラグ

```text
bs shop <query> [OPTIONS]
```

| フラグ | デフォルト | 用途 |
| :--- | :--- | :--- |
| `<query>` | 必須 | 商品検索語、GTIN/EAN/UPC バーコード、制限付き URL、または航空券/列車ルート。 |
| `--kind <kind>` | `product` | 検索モード: `product`、`barcode`、`flights`、`trains`。 |
| `--country <code>` | なし | 商品/価格検索用の任意の ISO 国コードフィルタ。 |
| `--currency <code>` | なし | Frankfurter FX 換算先の ISO 通貨コード（例: `USD`、`EUR`、`INR`、`JPY`）。 |
| `--limit <n>` | `10` | 返す商品または価格結果の上限。 |
| `--json` | `false` | 構造化 JSON (`ShopReport`) を出力。 |

### データソースと純 Rust コマースエンジン

- **Open Facts データベース (`OpenFactsDb`):** `Food`、`Products`、`Beauty`、`PetFood` の商品検索とバーコード解決。
- **Open Prices:** 店舗・地域メタデータ付きのクラウドソース実価格データ (`OpenPriceRecord`)。
- **Wikidata GTIN (`wdt:P3962`):** `WikidataGtinMatch` を返す SPARQL GTIN/EAN 解決。
- **任意の BYOK (`UPCITEMDB_KEY`):** 環境変数 `UPCITEMDB_KEY` が設定されている場合、`bs shop --kind barcode` は UPCitemdb も照会します。
- **Frankfurter FX (`FxRates`):** `FileCache` で 24 時間キャッシュ (`FX_CACHE_TTL`)。オフライン時は安全に `None` を返します。
- **旅行ディープリンク (`ComparisonLink`):** `--kind flights` と `--kind trains` はライブ運賃と偽らず、`source_type: "comparison_link"` タグ付きの決定論的検索 URL を生成します。
- **制限マーケットプレイス診断 (`MarketplaceDiagnostic`):** `amazon.*`、`walmart.com`、`target.com`、`ebay.*`、`flipkart.com`、`aliexpress.com`、`shopping.google.com` を検出し、`blocked_waf` / `captcha_required` の案内を返します。
- **`bs-extract::commerce`:** 純 Rust、`#![forbid(unsafe_code)]`、追加 Cargo 依存なし:
  - 固定小数点 `Money` (`amount_minor: i64`、`scale: u8`、`currency: String`)。オーバーフロー検証付き整数演算、half-away-from-zero 為替換算、0 桁小数通貨 (`JPY`、`KRW`) 対応。
  - `ShippingStatus` (`Free|Calculated|Unknown`)、`ItemCondition` (`New|Refurbished|Used|Unknown`)、`UnitMeasure` (`Kg|Gram|Liter|Milliliter|Count|Unknown`)、`compute_landed_price`、`compute_unit_price`。
  - 構造化ストア抽出器: `extract_json_ld_products` (`@graph`、`Offer`、`AggregateOffer`、`UnitPriceSpecification`、`OfferShippingDetails` 対応)、`extract_shopify_products_json` (`/products.json`、`/products/{handle}.json`)、`extract_woocommerce_products_json` (`/wp-json/wc/store/v1/products`)。
  - `match_offers` (`ExactGtin`、`ExactMpn`、`TitleOverlap`、`None`) と `sort_offers_best_value` (`New` を `Refurbished`/`Used`/`Unknown` より厳密に上位配置)。

### 使用例

```bash
# 通貨換算付きでオープン商品カタログを検索
bs shop "oat milk" --kind product --currency USD --limit 5 --json

# Open Facts、Open Prices、Wikidata でバーコードを解決
bs shop 3017620422003 --kind barcode --currency EUR --json

# 航空券・列車の決定論的比較リンクを生成
bs shop "NYC to LON" --kind flights --json
bs shop "LON to PAR" --kind trains --json
```

### MCP ツール

ツール名: `shop`（`full` 43 ツール、`custom`、`discover` 2 ツールの各モードで利用可能）。

**リクエスト:**

```json
{
  "name": "shop",
  "arguments": {
    "query": "3017620422003",
    "kind": "barcode",
    "currency": "EUR",
    "limit": 5
  }
}
```

**レスポンス例（抜粋）:**

```json
{
  "query": "3017620422003",
  "kind": "barcode",
  "products": [
    {
      "barcode": "3017620422003",
      "name": "Nutella",
      "source": "open_food_facts"
    }
  ],
  "prices": [],
  "diagnostics": []
}
```

### `config.toml` 設定項目

```toml
[features.shop]
enabled = true
```

```bash
bs config set features.shop.enabled false
```

### レート制限、安全性、自己修復 `ErrorEnvelope`

- **User-Agent とキャッシュ:** `beast-search/0.5.0` (`SHOP_USER_AGENT`) を送信し、Frankfurter の為替レートを 24 時間キャッシュして負荷を軽減します。
- **SSRF 保護:** すべての外向きリクエストに SSRF 検証およびリダイレクト再検証を適用します。
- **自己修復 `ErrorEnvelope`:** 不正な `--kind` や空クエリでは `hint` と `retry_example` を返します:

```json
{
  "error": "config",
  "message": "Unsupported shop kind 'cars'",
  "hint": "Use one of: product, barcode, flights, trains.",
  "retry_example": "bs shop \"oat milk\" --kind product --limit 5 --json"
}
```

- **BYOK と認証:** 必須 API キーはありません。`UPCITEMDB_KEY` はバーコード範囲拡張用の任意設定です。

### キーレス運用の現実的な境界

- **ボット/CAPTCHA 回避なし:** 制限付きマーケットプレイス (`amazon.*`、`walmart.com`、`target.com`、`ebay.*`、`flipkart.com`、`aliexpress.com`、`shopping.google.com`) は WAF/CAPTCHA を突破せず、`blocked_waf` / `captcha_required` を正直に報告します。
- **決定論的旅行リンク:** `--kind flights` と `--kind trains` は架空のライブ運賃ではなく `source_type: "comparison_link"` の URL を返します。
- **固定小数点計算:** 価格解析と為替換算は浮動小数点ではなく検証付き整数 `Money` 演算を使用します。

### よくある質問 (FAQ)

**`bs shop` は Amazon や Walmart の価格をスクレイピングしますか？**
いいえ。これらのサイトは厳格な WAF と CAPTCHA で保護されているため、正直に検出したうえでオープンカタログ・Open Prices・Wikidata GTIN・構造化ストア JSON に注力します。

**バーコード検索に API キーは必要ですか？**
いいえ。Open Food/Products/Beauty/Pet Food Facts、Open Prices、Wikidata `wdt:P3962` はキー不要です。`UPCITEMDB_KEY` は任意です。

**再生品や中古品はどのように順位付けされますか？**
`sort_offers_best_value` が `New` を `Refurbished`、`Used`、`Unknown` より厳密に上位へ分離するため、安い中古品が新品最安値として紛れ込みません。
