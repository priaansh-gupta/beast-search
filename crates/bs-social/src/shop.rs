#![forbid(unsafe_code)]
//! Zero-key open product/barcode lookup, crowdsourced prices, FX conversion,
//! deterministic travel comparison deep links, and honest marketplace bot-wall diagnostics.
//!
//! Data sources:
//! - Open Food Facts / Open Products Facts / Open Beauty Facts / Open Pet Food Facts (ODbL)
//! - Open Prices (`https://prices.openfoodfacts.org/api/v1/prices`, ODbL)
//! - Wikidata `wdt:P3962` GTIN SPARQL query builder & parser (CC0)
//! - Optional `UPCITEMDB_KEY` env var hook (disabled by default; zero errors when unset)
//! - Frankfurter FX (`https://api.frankfurter.dev/v2/rates`) with 24h [`FileCache`]
//! - Deterministic comparison deep links for `Flights` and `Trains` (`source_type: "comparison_link"`)

use std::collections::BTreeMap;
use std::fmt;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use bs_core::traits::{FetchRequest, Fetcher};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::cache::FileCache;
use crate::types::{SocialError, SocialResult};
use crate::util::{api_get, encode_param, fetch_text};

/// Polite, contactable `User-Agent` required by Open Food Facts and Wikimedia APIs.
pub const SHOP_USER_AGENT: &str = bs_core::USER_AGENT;

/// 24-hour TTL for cached Frankfurter FX rates.
pub const FX_CACHE_TTL: Duration = Duration::from_secs(86_400);

/// Maximum response body size for open product/price API calls (2 MiB).
pub const SHOP_MAX_BYTES: usize = 2 * 1024 * 1024;

/// Polite per-request timeout for shopping API calls (12 seconds).
pub const SHOP_TIMEOUT_MS: u64 = 12_000;

/// Default maximum results per shopping lookup.
pub const DEFAULT_SHOP_LIMIT: usize = 10;

/// Hard upper bound for shopping result limits.
pub const MAX_SHOP_LIMIT: usize = 50;

/// Zero-key Frankfurter FX v2 latest rates endpoint.
pub const FRANKFURTER_LATEST_URL: &str = "https://api.frankfurter.dev/v2/rates";

/// Zero-key Open Prices API endpoint (ODbL crowdsourced receipt prices).
pub const OPEN_PRICES_API_URL: &str = "https://prices.openfoodfacts.org/api/v1/prices";

/// Wikidata SPARQL endpoint for `wdt:P3962` GTIN lookups.
pub const WIKIDATA_SPARQL_URL: &str = "https://query.wikidata.org/sparql";

/// Zero-key JLCSearch electronic-component catalog API base URL.
pub const JLCSEARCH_BASE_URL: &str = "https://jlcsearch.tscircuit.com";

/// Optional environment variable name for UPCitemdb API access (disabled when unset).
pub const UPCITEMDB_KEY_ENV: &str = "UPCITEMDB_KEY";

const OPEN_FACTS_FIELDS: &str =
    "code,product_name,brands,categories,quantity,image_url,nutriscore_grade,stores,countries,url";

/// Shopping lookup category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub enum ShopKind {
    /// General product keyword search across open product databases.
    #[default]
    Product,
    /// Exact GTIN / EAN / UPC barcode lookup across open product databases + Open Prices + Wikidata.
    Barcode,
    /// Deterministic flight comparison deep links (never fabricates live airfare).
    Flights,
    /// Deterministic train/rail comparison deep links (never fabricates live fares).
    Trains,
}

impl ShopKind {
    /// Canonical kebab-case slug.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Product => "product",
            Self::Barcode => "barcode",
            Self::Flights => "flights",
            Self::Trains => "trains",
        }
    }

    /// Parses a user-supplied shopping kind string or common alias.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let norm = input.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match norm.as_str() {
            "product" | "products" | "item" | "search" => Some(Self::Product),
            "barcode" | "gtin" | "ean" | "upc" => Some(Self::Barcode),
            "flight" | "flights" | "air" | "airfare" => Some(Self::Flights),
            "train" | "trains" | "rail" => Some(Self::Trains),
            _ => None,
        }
    }
}

impl fmt::Display for ShopKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for ShopKind {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            SocialError::InvalidInput(format!(
                "unknown shop kind '{s}'; expected one of: product, barcode, flights, trains"
            ))
        })
    }
}

/// Query parameters for [`search_shop`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopQuery {
    /// Search terms, barcode digits, route string (e.g. `"SFO to LHR"`), or gated marketplace URL.
    pub query: String,
    /// Lookup kind.
    pub kind: ShopKind,
    /// Optional ISO-3166 country code filter hint (e.g. `"US"`, `"GB"`, `"IN"`).
    pub country: Option<String>,
    /// Optional ISO-4217 target currency code for FX conversion (e.g. `"USD"`, `"EUR"`).
    pub currency: Option<String>,
    /// Maximum items returned per section.
    pub limit: usize,
}

impl ShopQuery {
    /// Creates a new [`ShopQuery`] with sensible defaults.
    #[must_use]
    pub fn new(query: impl Into<String>, kind: ShopKind) -> Self {
        Self {
            query: query.into(),
            kind,
            country: None,
            currency: None,
            limit: DEFAULT_SHOP_LIMIT,
        }
    }

    /// Sets the target country code hint.
    #[must_use]
    pub fn with_country(mut self, country: impl Into<String>) -> Self {
        let trimmed = country.into().trim().to_ascii_uppercase();
        self.country = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self
    }

    /// Sets the target ISO-4217 currency code.
    #[must_use]
    pub fn with_currency(mut self, currency: impl Into<String>) -> Self {
        let trimmed = currency.into().trim().to_ascii_uppercase();
        self.currency = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self
    }

    /// Sets the result limit, clamped to `0..=MAX_SHOP_LIMIT`.
    #[must_use]
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit.min(MAX_SHOP_LIMIT);
        self
    }
}

/// Supported Open Facts open-data product databases (ODbL).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum OpenFactsDb {
    /// Open Food Facts.
    Food,
    /// Open Products Facts (general consumer products).
    Products,
    /// Open Beauty Facts (cosmetics & personal care).
    Beauty,
    /// Open Pet Food Facts.
    PetFood,
}

impl OpenFactsDb {
    /// All supported Open Facts databases in query priority order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[Self::Food, Self::Products, Self::Beauty, Self::PetFood]
    }

    /// Short canonical identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Food => "open-food-facts",
            Self::Products => "open-products-facts",
            Self::Beauty => "open-beauty-facts",
            Self::PetFood => "open-pet-food-facts",
        }
    }

    /// Base HTTPS origin for the database.
    #[must_use]
    pub const fn base_url(self) -> &'static str {
        match self {
            Self::Food => "https://world.openfoodfacts.org",
            Self::Products => "https://world.openproductsfacts.org",
            Self::Beauty => "https://world.openbeautyfacts.org",
            Self::PetFood => "https://world.openpetfoodfacts.org",
        }
    }
}

/// Product record from an open product/barcode database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopProduct {
    /// Barcode / GTIN / EAN / UPC code if present.
    pub code: Option<String>,
    /// Product display name.
    pub name: String,
    /// Brand names string.
    pub brands: Option<String>,
    /// Category list string.
    pub categories: Option<String>,
    /// Package quantity / net weight.
    pub quantity: Option<String>,
    /// Stores string reported by contributors.
    pub stores: Option<String>,
    /// Countries string reported by contributors.
    pub countries: Option<String>,
    /// Nutri-Score grade (`a`–`e`) when available (Open Food Facts).
    pub nutriscore_grade: Option<String>,
    /// Product image URL if present.
    pub image_url: Option<String>,
    /// Canonical product page URL.
    pub url: Option<String>,
    /// Source database slug (e.g. `"open-food-facts"`).
    pub source_db: String,
    /// API endpoint URL that returned this record.
    pub source_url: String,
}

/// Crowdsourced receipt price entry from Open Prices (ODbL).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OpenPriceRecord {
    /// Barcode / GTIN code if present.
    pub product_code: Option<String>,
    /// Product name if present.
    pub product_name: Option<String>,
    /// Original recorded price.
    pub price: f64,
    /// Original ISO-4217 currency code.
    pub currency: String,
    /// Price converted into target report currency when FX rates are available.
    pub converted_price: Option<f64>,
    /// Target currency code for `converted_price`.
    pub converted_currency: Option<String>,
    /// Store / location name if present.
    pub location_name: Option<String>,
    /// Location country code if present.
    pub location_country: Option<String>,
    /// Receipt observation date (`YYYY-MM-DD`).
    pub date: Option<String>,
    /// Data source tag (`"open-prices-odbl"`).
    pub source: String,
    /// Source API URL.
    pub source_url: String,
}

/// Wikidata `wdt:P3962` GTIN entity match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WikidataGtinMatch {
    /// Wikidata entity URI (e.g. `http://www.wikidata.org/entity/Q...`).
    pub item_uri: String,
    /// Matched GTIN value.
    pub gtin: String,
    /// English label if available.
    pub label: Option<String>,
    /// English description if available.
    pub description: Option<String>,
}

/// Frankfurter FX exchange-rate snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FxRates {
    /// Base ISO-4217 currency code (uppercase).
    pub base: String,
    /// Reference date reported by Frankfurter (`YYYY-MM-DD`).
    pub date: Option<String>,
    /// Map of uppercase ISO-4217 target code to rate per 1 unit of `base`.
    pub rates: BTreeMap<String, f64>,
}

impl FxRates {
    /// Converts `amount` from `self.base` into `to_currency` (case-insensitive).
    #[must_use]
    pub fn convert(&self, amount: f64, to_currency: &str) -> Option<f64> {
        if !amount.is_finite() {
            return None;
        }
        let target = to_currency.trim().to_ascii_uppercase();
        if target == self.base {
            return Some(round_money(amount));
        }
        let rate = *self.rates.get(&target)?;
        if !rate.is_finite() || rate <= 0.0 {
            return None;
        }
        Some(round_money(amount * rate))
    }

    /// Converts `amount` from `from_currency` to `to_currency` using this snapshot.
    #[must_use]
    pub fn convert_between(
        &self,
        amount: f64,
        from_currency: &str,
        to_currency: &str,
    ) -> Option<f64> {
        if !amount.is_finite() {
            return None;
        }
        let from = from_currency.trim().to_ascii_uppercase();
        let to = to_currency.trim().to_ascii_uppercase();
        if from == to {
            return Some(round_money(amount));
        }
        if from == self.base {
            return self.convert(amount, &to);
        }
        let from_rate = *self.rates.get(&from)?;
        if !from_rate.is_finite() || from_rate <= 0.0 {
            return None;
        }
        let in_base = amount / from_rate;
        if to == self.base {
            return Some(round_money(in_base));
        }
        let to_rate = *self.rates.get(&to)?;
        if !to_rate.is_finite() || to_rate <= 0.0 {
            return None;
        }
        Some(round_money(in_base * to_rate))
    }
}

/// Deterministic comparison deep link for flights or trains.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComparisonLink {
    /// Provider name (e.g. `"Google Flights"`, `"Skyscanner"`, `"Trainline"`).
    pub provider: String,
    /// Human-readable link label.
    pub label: String,
    /// Official comparison URL.
    pub url: String,
    /// Always `"comparison_link"` to distinguish deep links from scraped fares.
    pub source_type: String,
    /// Short provenance note.
    pub note: String,
}

/// Honest bot-wall / WAF diagnostic for gated mega-marketplaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketplaceDiagnostic {
    /// Marketplace display name.
    pub marketplace: String,
    /// Matched normalized host.
    pub host: String,
    /// Machine-readable gate classification (`"blocked_waf"` or `"captcha_required"`).
    pub status: String,
    /// Explanation of why automated zero-key scraping is refused.
    pub reason: String,
    /// Actionable alternative guidance for the user or agent.
    pub hint: String,
}

/// Structured report returned by [`search_shop`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShopReport {
    /// Original query string.
    pub query: String,
    /// Requested or inferred ISO-4217 currency code.
    pub currency: Option<String>,
    /// Frankfurter FX snapshot used for currency conversion, if any.
    pub fx_used: Option<FxRates>,
    /// Matched open-database products (explicit empty array when none).
    pub products: Vec<ShopProduct>,
    /// Crowdsourced Open Prices receipt records (explicit empty array when none).
    pub prices: Vec<OpenPriceRecord>,
    /// Wikidata GTIN (`wdt:P3962`) matches (explicit empty array when none).
    pub wikidata_matches: Vec<WikidataGtinMatch>,
    /// Deterministic flight/train comparison deep links (explicit empty array when none).
    pub comparison_links: Vec<ComparisonLink>,
    /// Honest bot-wall diagnostics for gated marketplaces (explicit empty array when none).
    pub diagnostics: Vec<MarketplaceDiagnostic>,
    /// Non-fatal warnings from individual upstream sources.
    pub warnings: Vec<String>,
}

impl ShopReport {
    fn empty(query: &ShopQuery) -> Self {
        Self {
            query: query.query.clone(),
            currency: query.currency.clone(),
            fx_used: None,
            products: Vec::new(),
            prices: Vec::new(),
            wikidata_matches: Vec::new(),
            comparison_links: Vec::new(),
            diagnostics: Vec::new(),
            warnings: Vec::new(),
        }
    }
}

/// Builds a polite, bounded, fallback-free `FetchRequest` with `User-Agent` set to [`SHOP_USER_AGENT`].
#[must_use]
pub fn shop_api_get(url: impl Into<String>) -> FetchRequest {
    let mut req = api_get(url);
    req.max_bytes = SHOP_MAX_BYTES;
    req.timeout_ms = SHOP_TIMEOUT_MS;
    req.headers
        .retain(|(k, _)| !k.eq_ignore_ascii_case("user-agent"));
    req.headers
        .push(("User-Agent".to_string(), SHOP_USER_AGENT.to_string()));
    req
}

/// Builds an Open Facts v2 barcode lookup URL.
#[must_use]
pub fn build_open_facts_product_url(db: OpenFactsDb, code: &str) -> String {
    let clean = sanitize_digits(code);
    format!(
        "{}/api/v2/product/{}.json?fields={OPEN_FACTS_FIELDS}",
        db.base_url(),
        encode_param(&clean)
    )
}

/// Builds an Open Facts JSON search URL.
#[must_use]
pub fn build_open_facts_search_url(db: OpenFactsDb, query: &str, limit: usize) -> String {
    let page_size = limit.clamp(1, MAX_SHOP_LIMIT);
    format!(
        "{}/cgi/search.pl?search_terms={}&search_simple=1&action=process&json=1&page_size={page_size}&fields={OPEN_FACTS_FIELDS}",
        db.base_url(),
        encode_param(query),
        page_size = page_size
    )
}

/// Builds an Open Prices API URL for a barcode or search query.
#[must_use]
pub fn build_open_prices_url(code_or_query: &str, currency: Option<&str>, limit: usize) -> String {
    let size = limit.clamp(1, MAX_SHOP_LIMIT);
    let digits = sanitize_digits(code_or_query);
    let mut url = if digits.len() >= 8 && digits.len() == code_or_query.trim().len() {
        format!(
            "{OPEN_PRICES_API_URL}?product_code={}&size={size}",
            encode_param(&digits)
        )
    } else {
        format!(
            "{OPEN_PRICES_API_URL}?product_name__icontains={}&size={size}",
            encode_param(code_or_query)
        )
    };
    if let Some(curr) = currency.map(str::trim).filter(|s| !s.is_empty()) {
        url.push_str("&currency=");
        url.push_str(&encode_param(&curr.to_ascii_uppercase()));
    }
    url
}

/// Builds a sanitized Wikidata SPARQL query for GTIN property `wdt:P3962`.
///
/// Only ASCII digits are interpolated into the literal to prevent SPARQL injection.
#[must_use]
pub fn build_wikidata_gtin_sparql(gtin: &str) -> String {
    let digits = sanitize_digits(gtin);
    format!(
        "SELECT ?item ?itemLabel ?itemDescription WHERE {{ ?item wdt:P3962 \"{digits}\" . SERVICE wikibase:label {{ bd:serviceParam wikibase:language \"en\". }} }} LIMIT 5"
    )
}

/// Builds the full Wikidata SPARQL endpoint URL for a GTIN lookup.
#[must_use]
pub fn build_wikidata_gtin_url(gtin: &str) -> String {
    let sparql = build_wikidata_gtin_sparql(gtin);
    format!(
        "{WIKIDATA_SPARQL_URL}?format=json&query={}",
        encode_param(&sparql)
    )
}

/// Builds a zero-key JLCSearch electronic-component lookup URL.
///
/// Uses `/components/list.json` when `category` is empty or contains non-slug characters,
/// otherwise `/{category}/list.json`.
#[must_use]
pub fn build_jlcsearch_url(query: &str, category: &str, limit: usize) -> String {
    let size = limit.clamp(1, MAX_SHOP_LIMIT);
    let cat = category.trim().to_ascii_lowercase();
    let path = if !cat.is_empty()
        && cat
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        format!("{cat}/list.json")
    } else {
        "components/list.json".to_string()
    };
    let q = query.trim();
    if q.is_empty() {
        format!("{JLCSEARCH_BASE_URL}/{path}?limit={size}")
    } else {
        format!(
            "{JLCSEARCH_BASE_URL}/{path}?search={}&limit={size}",
            encode_param(q)
        )
    }
}

/// Builds a lightweight [`ComparisonLink`] pointing to JLCSearch for electronic components.
#[must_use]
pub fn build_jlcsearch_comparison_link(query: &str, category: &str) -> ComparisonLink {
    let trimmed = query.trim();
    ComparisonLink {
        provider: "JLCSearch".to_string(),
        label: format!("Search electronic components on JLCSearch: {trimmed}"),
        url: build_jlcsearch_url(trimmed, category, DEFAULT_SHOP_LIMIT),
        source_type: "comparison_link".to_string(),
        note: "Zero-key JLCSearch catalog link; verify live stock and pricing directly."
            .to_string(),
    }
}

/// Returns the optional `UPCITEMDB_KEY` environment variable when set and non-empty.
///
/// Disabled by default; never errors when unset.
#[must_use]
pub fn upcitemdb_api_key() -> Option<String> {
    std::env::var(UPCITEMDB_KEY_ENV)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Builds the UPCitemdb v1 lookup URL (only used when [`upcitemdb_api_key`] is configured).
#[must_use]
pub fn build_upcitemdb_url(upc: &str) -> String {
    format!(
        "https://api.upcitemdb.com/prod/v1/lookup?upc={}",
        encode_param(&sanitize_digits(upc))
    )
}

/// Parses an Open Facts v2 single-product JSON payload.
#[must_use]
pub fn parse_open_facts_product(
    json: &str,
    db: OpenFactsDb,
    source_url: &str,
) -> Option<ShopProduct> {
    let val: Value = serde_json::from_str(json).ok()?;
    let status = val.get("status").and_then(Value::as_i64).unwrap_or(0);
    if status != 1 {
        return None;
    }
    let product = val.get("product")?;
    let fallback_code = opt_str(&val, "code");
    product_from_value(product, db, source_url, fallback_code)
}

/// Parses an Open Facts search JSON payload (`/cgi/search.pl?...&json=1`).
#[must_use]
pub fn parse_open_facts_search(
    json: &str,
    db: OpenFactsDb,
    source_url: &str,
    limit: usize,
) -> Vec<ShopProduct> {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(items) = val.get("products").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|p| product_from_value(p, db, source_url, None))
        .take(limit.clamp(1, MAX_SHOP_LIMIT))
        .collect()
}

fn product_from_value(
    product: &Value,
    db: OpenFactsDb,
    source_url: &str,
    fallback_code: Option<String>,
) -> Option<ShopProduct> {
    let name = opt_str(product, "product_name")
        .or_else(|| opt_str(product, "product_name_en"))
        .or_else(|| opt_str(product, "generic_name"))
        .map(|s| bs_extract::commerce::decode_basic_entities(&s))?;
    let code = opt_str(product, "code").or(fallback_code);
    let url = opt_str(product, "url").or_else(|| {
        code.as_deref()
            .map(|c| format!("{}/product/{c}", db.base_url()))
    });
    Some(ShopProduct {
        code,
        name,
        brands: opt_str(product, "brands").map(|s| bs_extract::commerce::decode_basic_entities(&s)),
        categories: opt_str(product, "categories")
            .map(|s| bs_extract::commerce::decode_basic_entities(&s)),
        quantity: opt_str(product, "quantity"),
        stores: opt_str(product, "stores"),
        countries: opt_str(product, "countries"),
        nutriscore_grade: opt_str(product, "nutriscore_grade"),
        image_url: opt_str(product, "image_url"),
        url,
        source_db: db.as_str().to_string(),
        source_url: source_url.to_string(),
    })
}

/// Parses an Open Prices `/api/v1/prices` JSON response.
#[must_use]
pub fn parse_open_prices_response(
    json: &str,
    source_url: &str,
    limit: usize,
) -> Vec<OpenPriceRecord> {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let price = item.get("price").and_then(Value::as_f64)?;
            if !price.is_finite() || price < 0.0 {
                return None;
            }
            let currency = opt_str(item, "currency")
                .map(|s| s.to_ascii_uppercase())
                .unwrap_or_else(|| "EUR".to_string());
            let loc = item.get("location");
            let product = item.get("product");
            let product_name = opt_str(item, "product_name")
                .or_else(|| product.and_then(|p| opt_str(p, "product_name")))
                .filter(|s| !s.trim().is_empty())?;
            Some(OpenPriceRecord {
                product_code: opt_str(item, "product_code")
                    .or_else(|| product.and_then(|p| opt_str(p, "code"))),
                product_name: Some(product_name),
                price,
                currency,
                converted_price: None,
                converted_currency: None,
                location_name: loc.and_then(|l| opt_str(l, "osm_name")),
                location_country: loc.and_then(|l| opt_str(l, "osm_address_country_code")),
                date: opt_str(item, "date"),
                source: "open-prices-odbl".to_string(),
                source_url: source_url.to_string(),
            })
        })
        .take(limit.clamp(1, MAX_SHOP_LIMIT))
        .collect()
}

/// Parses a Wikidata SPARQL JSON response for `wdt:P3962` GTIN lookups.
#[must_use]
pub fn parse_wikidata_gtin_response(json: &str, gtin: &str) -> Vec<WikidataGtinMatch> {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(bindings) = val
        .get("results")
        .and_then(|r| r.get("bindings"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    let clean_gtin = sanitize_digits(gtin);
    bindings
        .iter()
        .filter_map(|row| {
            let item_uri = sparql_binding_val(row, "item")?;
            Some(WikidataGtinMatch {
                item_uri,
                gtin: clean_gtin.clone(),
                label: sparql_binding_val(row, "itemLabel"),
                description: sparql_binding_val(row, "itemDescription"),
            })
        })
        .collect()
}

/// Parses an optional UPCitemdb v1 JSON lookup response.
#[must_use]
pub fn parse_upcitemdb_response(json: &str, source_url: &str) -> Vec<ShopProduct> {
    let Ok(val) = serde_json::from_str::<Value>(json) else {
        return Vec::new();
    };
    let Some(items) = val.get("items").and_then(Value::as_array) else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let name = opt_str(item, "title")?;
            let image_url = item
                .get("images")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(Value::as_str)
                .map(str::to_string);
            Some(ShopProduct {
                code: opt_str(item, "upc").or_else(|| opt_str(item, "ean")),
                name,
                brands: opt_str(item, "brand"),
                categories: opt_str(item, "category"),
                quantity: opt_str(item, "size"),
                stores: None,
                countries: None,
                nutriscore_grade: None,
                image_url,
                url: None,
                source_db: "upcitemdb".to_string(),
                source_url: source_url.to_string(),
            })
        })
        .collect()
}

/// Parses a Frankfurter FX v2 JSON payload (`[{date,base,quote,rate}]` or
/// `{date,base,quote,rate}`), with fallback support for v1
/// (`{base,date,rates:{...}}`).
#[must_use]
pub fn parse_frankfurter_fx(json: &str) -> Option<FxRates> {
    let val: Value = serde_json::from_str(json).ok()?;
    if let Some(items) = val.as_array() {
        return parse_frankfurter_fx_v2_slice(items);
    }
    if let Some(obj) = val.as_object() {
        // v2 single pair object: {date, base, quote, rate}
        if obj.contains_key("quote") && obj.contains_key("rate") {
            return parse_frankfurter_fx_v2_slice(std::slice::from_ref(&val));
        }
        // v1 fallback object: {base, date, rates: {...}}
        let base = opt_str(&val, "base")?.to_ascii_uppercase();
        let date = opt_str(&val, "date");
        let rates_obj = val.get("rates")?.as_object()?;
        let mut rates = BTreeMap::new();
        for (k, v) in rates_obj {
            if let Some(rate) = v.as_f64()
                && rate.is_finite()
                && rate > 0.0
            {
                rates.insert(k.trim().to_ascii_uppercase(), rate);
            }
        }
        if rates.is_empty() {
            return None;
        }
        return Some(FxRates { base, date, rates });
    }
    None
}

fn parse_frankfurter_fx_v2_slice(items: &[Value]) -> Option<FxRates> {
    let mut base: Option<String> = None;
    let mut date: Option<String> = None;
    let mut rates = BTreeMap::new();

    for item in items {
        let Some(item_base) = opt_str(item, "base").map(|s| s.to_ascii_uppercase()) else {
            continue;
        };
        let Some(quote) = opt_str(item, "quote").map(|s| s.to_ascii_uppercase()) else {
            continue;
        };
        let Some(rate) = item.get("rate").and_then(Value::as_f64) else {
            continue;
        };
        if !rate.is_finite() || rate <= 0.0 {
            continue;
        }
        match base.as_deref() {
            None => base = Some(item_base),
            Some(existing) if existing == item_base => {}
            Some(_) => continue,
        }
        if date.is_none() {
            date = opt_str(item, "date");
        }
        rates.insert(quote, rate);
    }

    let base = base?;
    if rates.is_empty() {
        return None;
    }
    Some(FxRates { base, date, rates })
}

/// Fetches Frankfurter FX rates for `base_currency`, cached for 24h in [`FileCache`].
///
/// Returns `None` gracefully if offline, rate-limited, or the response is invalid.
pub async fn fetch_fx_rates(fetcher: &dyn Fetcher, base_currency: &str) -> Option<FxRates> {
    let base = base_currency.trim().to_ascii_uppercase();
    if base.len() != 3 || !base.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let cache = FileCache::new("shop-fx");
    let cache_key = format!("frankfurter-v2-latest-{base}");
    if let Some(cached) = cache.get_with_ttl::<FxRates>(&cache_key, FX_CACHE_TTL) {
        return Some(cached);
    }
    let url = format!("{FRANKFURTER_LATEST_URL}?base={}", encode_param(&base));
    let body = fetch_text(fetcher, shop_api_get(url), "frankfurter-fx")
        .await
        .ok()?;
    let parsed = parse_frankfurter_fx(&body)?;
    cache.set(&cache_key, &parsed, FX_CACHE_TTL);
    Some(parsed)
}

/// Builds deterministic, official comparison deep links for flight searches.
///
/// Honestly labeled with `source_type: "comparison_link"`. Never pretends to scrape live airfare.
#[must_use]
pub fn build_flight_comparison_links(query: &str, currency: Option<&str>) -> Vec<ComparisonLink> {
    let trimmed = query.trim();
    let encoded = encode_param(trimmed);
    let curr_param = currency
        .map(|c| c.trim().to_ascii_uppercase())
        .filter(|c| c.len() == 3 && c.chars().all(|ch| ch.is_ascii_alphabetic()));
    let gf_curr = curr_param
        .as_deref()
        .map(|c| format!("&curr={c}"))
        .unwrap_or_default();
    let sky_curr = curr_param
        .as_deref()
        .map(|c| format!("?currency={c}"))
        .unwrap_or_default();

    vec![
        ComparisonLink {
            provider: "Google Flights".to_string(),
            label: format!("Compare flights on Google Flights: {trimmed}"),
            url: format!("https://www.google.com/travel/flights?q={encoded}{gf_curr}"),
            source_type: "comparison_link".to_string(),
            note: "Official deep link; live airfare must be viewed directly on provider."
                .to_string(),
        },
        ComparisonLink {
            provider: "Skyscanner".to_string(),
            label: format!("Compare flights on Skyscanner: {trimmed}"),
            url: format!("https://www.skyscanner.com/transport/flights/{encoded}/{sky_curr}"),
            source_type: "comparison_link".to_string(),
            note: "Official comparison link; live availability and taxes change dynamically."
                .to_string(),
        },
        ComparisonLink {
            provider: "Kayak".to_string(),
            label: format!("Compare flights on Kayak: {trimmed}"),
            url: format!("https://www.kayak.com/flights?q={encoded}"),
            source_type: "comparison_link".to_string(),
            note: "Official comparison link; no live airfare scraped.".to_string(),
        },
    ]
}

/// Builds deterministic, official comparison deep links for train / rail searches.
///
/// Honestly labeled with `source_type: "comparison_link"`. Never pretends to scrape live fares.
#[must_use]
pub fn build_train_comparison_links(query: &str, currency: Option<&str>) -> Vec<ComparisonLink> {
    let trimmed = query.trim();
    let encoded = encode_param(trimmed);
    let curr_note = currency
        .map(|c| format!(" (target currency: {})", c.trim().to_ascii_uppercase()))
        .unwrap_or_default();

    vec![
        ComparisonLink {
            provider: "Trainline".to_string(),
            label: format!("Compare rail options on Trainline: {trimmed}"),
            url: format!("https://www.thetrainline.com/search?q={encoded}"),
            source_type: "comparison_link".to_string(),
            note: format!(
                "Official rail comparison link{curr_note}; verify live schedules on provider."
            ),
        },
        ComparisonLink {
            provider: "Rome2Rio".to_string(),
            label: format!("Compare multi-modal routes on Rome2Rio: {trimmed}"),
            url: format!("https://www.rome2rio.com/map/{encoded}"),
            source_type: "comparison_link".to_string(),
            note: format!("Official route comparison link{curr_note}; estimates only."),
        },
        ComparisonLink {
            provider: "Rail Europe".to_string(),
            label: format!("Check rail passes & routes on Rail Europe: {trimmed}"),
            url: format!("https://www.raileurope.com/en/destinations?q={encoded}"),
            source_type: "comparison_link".to_string(),
            note: format!("Official rail offer directory{curr_note}; live fares not scraped."),
        },
    ]
}

/// Detects mega-marketplaces protected by aggressive WAF/CAPTCHA bot walls.
///
/// Returns honest diagnostic guidance and never attempts to bypass anti-bot challenges
/// or fabricate prices.
#[must_use]
pub fn detect_gated_marketplace(host_or_url: &str) -> Option<MarketplaceDiagnostic> {
    let host = extract_normalized_host(host_or_url)?;

    let (marketplace, status) = if matches_tld_wildcard(&host, "amazon") {
        ("Amazon", "captcha_required")
    } else if host_is_or_subdomain(&host, "walmart.com") {
        ("Walmart", "blocked_waf")
    } else if host_is_or_subdomain(&host, "target.com") {
        ("Target", "blocked_waf")
    } else if matches_tld_wildcard(&host, "ebay") {
        ("eBay", "blocked_waf")
    } else if host_is_or_subdomain(&host, "flipkart.com") {
        ("Flipkart", "blocked_waf")
    } else if host_is_or_subdomain(&host, "aliexpress.com") {
        ("AliExpress", "captcha_required")
    } else if host == "shopping.google.com" || host.ends_with(".shopping.google.com") {
        ("Google Shopping", "captcha_required")
    } else {
        return None;
    };

    Some(MarketplaceDiagnostic {
        marketplace: marketplace.to_string(),
        host,
        status: status.to_string(),
        reason: format!(
            "{marketplace} deploys automated WAF/CAPTCHA gates that block zero-key scraping."
        ),
        hint: "Use open product/barcode databases (Open Food Facts, Open Prices, Wikidata GTIN), official merchant APIs, or open the marketplace directly in a browser.".to_string(),
    })
}

/// Executes a zero-key shopping lookup with graceful offline/error degradation.
///
/// Always returns explicit empty vectors (`[]`) for missing sections and never panics.
pub async fn search_shop(fetcher: Arc<dyn Fetcher>, query: ShopQuery) -> SocialResult<ShopReport> {
    let trimmed = query.query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::InvalidInput(
            "shop query must not be empty".to_string(),
        ));
    }
    if query.limit == 0 {
        return Ok(ShopReport::empty(&query));
    }
    let limit = query.limit.clamp(1, MAX_SHOP_LIMIT);
    let mut report = ShopReport::empty(&query);

    if let Some(diag) = detect_gated_marketplace(trimmed) {
        report.warnings.push(format!(
            "{} is gated ({}); no prices fabricated.",
            diag.marketplace, diag.status
        ));
        report.diagnostics.push(diag);
        return Ok(report);
    }

    match query.kind {
        ShopKind::Flights => {
            report.comparison_links =
                build_flight_comparison_links(trimmed, query.currency.as_deref());
            return Ok(report);
        }
        ShopKind::Trains => {
            report.comparison_links =
                build_train_comparison_links(trimmed, query.currency.as_deref());
            return Ok(report);
        }
        ShopKind::Barcode => {
            let digits = sanitize_digits(trimmed);
            if digits.is_empty() {
                report.warnings.push(
                    "Barcode query contained no digits; returning empty product list.".to_string(),
                );
                return Ok(report);
            }
            for db in OpenFactsDb::all() {
                let url = build_open_facts_product_url(*db, &digits);
                match fetch_text(fetcher.as_ref(), shop_api_get(&url), db.as_str()).await {
                    Ok(body) => {
                        if let Some(product) = parse_open_facts_product(&body, *db, &url) {
                            report.products.push(product);
                        }
                    }
                    Err(e) => report.warnings.push(format!("{}: {e}", db.as_str())),
                }
            }

            if let Some(api_key) = upcitemdb_api_key() {
                let url = build_upcitemdb_url(&digits);
                let mut req = shop_api_get(&url);
                req.headers.push(("user_key".to_string(), api_key));
                req.headers
                    .push(("key_type".to_string(), "3scale".to_string()));
                match fetch_text(fetcher.as_ref(), req, "upcitemdb").await {
                    Ok(body) => {
                        report
                            .products
                            .extend(parse_upcitemdb_response(&body, &url));
                    }
                    Err(e) => report.warnings.push(format!("upcitemdb: {e}")),
                }
            }

            let prices_url = build_open_prices_url(&digits, query.currency.as_deref(), limit);
            match fetch_text(fetcher.as_ref(), shop_api_get(&prices_url), "open-prices").await {
                Ok(body) => {
                    report.prices = parse_open_prices_response(&body, &prices_url, limit);
                }
                Err(e) => report.warnings.push(format!("open-prices: {e}")),
            }

            let wd_url = build_wikidata_gtin_url(&digits);
            match fetch_text(fetcher.as_ref(), shop_api_get(&wd_url), "wikidata-gtin").await {
                Ok(body) => {
                    report.wikidata_matches = parse_wikidata_gtin_response(&body, &digits);
                }
                Err(e) => report.warnings.push(format!("wikidata-gtin: {e}")),
            }
        }
        ShopKind::Product => {
            for db in OpenFactsDb::all() {
                let url = build_open_facts_search_url(*db, trimmed, limit);
                match fetch_text(fetcher.as_ref(), shop_api_get(&url), db.as_str()).await {
                    Ok(body) => {
                        let remaining = limit.saturating_sub(report.products.len());
                        if remaining == 0 {
                            break;
                        }
                        report
                            .products
                            .extend(parse_open_facts_search(&body, *db, &url, remaining));
                    }
                    Err(e) => report.warnings.push(format!("{}: {e}", db.as_str())),
                }
                if report.products.len() >= limit {
                    break;
                }
            }

            let prices_url = build_open_prices_url(trimmed, query.currency.as_deref(), limit);
            match fetch_text(fetcher.as_ref(), shop_api_get(&prices_url), "open-prices").await {
                Ok(body) => {
                    let q_tokens: Vec<String> = trimmed
                        .split(|c: char| !c.is_alphanumeric())
                        .filter(|t| t.len() >= 2)
                        .map(str::to_ascii_lowercase)
                        .collect();
                    report.prices = parse_open_prices_response(&body, &prices_url, limit)
                        .into_iter()
                        .filter(|p| {
                            let Some(name) = p.product_name.as_deref() else {
                                return false;
                            };
                            let name_lc = name.to_ascii_lowercase();
                            q_tokens.is_empty() || q_tokens.iter().any(|t| name_lc.contains(t))
                        })
                        .collect();
                }
                Err(e) => report.warnings.push(format!("open-prices: {e}")),
            }
        }
    }

    if let Some(target_curr) = query.currency.as_deref() {
        let needs_fx = report
            .prices
            .iter()
            .any(|p| !p.currency.eq_ignore_ascii_case(target_curr));
        if needs_fx && let Some(fx) = fetch_fx_rates(fetcher.as_ref(), target_curr).await {
            for price in &mut report.prices {
                if let Some(converted) =
                    fx.convert_between(price.price, &price.currency, target_curr)
                {
                    price.converted_price = Some(converted);
                    price.converted_currency = Some(target_curr.to_ascii_uppercase());
                }
            }
            report.fx_used = Some(fx);
        }
    }

    Ok(report)
}

fn sanitize_digits(input: &str) -> String {
    input.chars().filter(char::is_ascii_digit).collect()
}

fn opt_str(val: &Value, key: &str) -> Option<String> {
    val.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn sparql_binding_val(row: &Value, key: &str) -> Option<String> {
    row.get(key)
        .and_then(|obj| obj.get("value"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn round_money(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

fn extract_normalized_host(host_or_url: &str) -> Option<String> {
    let trimmed = host_or_url.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(parsed) = Url::parse(trimmed) {
        return parsed
            .host_str()
            .map(|h| h.trim_end_matches('.').to_ascii_lowercase());
    }
    if trimmed.contains(' ') {
        return None;
    }
    let candidate = format!("https://{trimmed}");
    Url::parse(&candidate).ok().and_then(|u| {
        u.host_str()
            .map(|h| h.trim_end_matches('.').to_ascii_lowercase())
    })
}

fn host_is_or_subdomain(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

fn matches_tld_wildcard(host: &str, brand: &str) -> bool {
    let labels: Vec<&str> = host.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    for (idx, label) in labels.iter().enumerate() {
        if *label == brand && idx + 1 < labels.len() {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    const OFF_PRODUCT_FIXTURE: &str = r#"{
        "code": "3017620422003",
        "status": 1,
        "product": {
            "code": "3017620422003",
            "product_name": "Nutella",
            "brands": "Ferrero",
            "categories": "Spreads, Sweet spreads",
            "quantity": "400 g",
            "stores": "Carrefour",
            "countries": "France, Germany",
            "nutriscore_grade": "e",
            "image_url": "https://images.openfoodfacts.org/images/products/nutella.jpg",
            "url": "https://world.openfoodfacts.org/product/3017620422003/nutella"
        }
    }"#;

    const OFF_SEARCH_FIXTURE: &str = r#"{
        "count": 2,
        "products": [
            {
                "code": "001",
                "product_name": "Organic Oat Milk",
                "brands": "Oatly",
                "quantity": "1 L"
            },
            {
                "code": "002",
                "product_name": "Barista Oat Drink",
                "brands": "Minor Figures",
                "quantity": "1 L"
            }
        ]
    }"#;

    const OPEN_PRICES_FIXTURE: &str = r#"{
        "items": [
            {
                "product_code": "3017620422003",
                "product_name": "Nutella",
                "price": 3.49,
                "currency": "EUR",
                "date": "2026-11-12",
                "location": {
                    "osm_name": "Carrefour Market",
                    "osm_address_country_code": "FR"
                }
            }
        ]
    }"#;

    const FRANKFURTER_FIXTURE: &str = r#"{
        "amount": 1.0,
        "base": "USD",
        "date": "2026-12-20",
        "rates": {
            "EUR": 0.92,
            "GBP": 0.79,
            "INR": 84.5
        }
    }"#;

    const FRANKFURTER_V2_FIXTURE: &str = r#"[
        {"date": "2026-12-20", "base": "USD", "quote": "EUR", "rate": 0.92},
        {"date": "2026-12-20", "base": "USD", "quote": "GBP", "rate": 0.79},
        {"date": "2026-12-20", "base": "USD", "quote": "INR", "rate": 84.5}
    ]"#;

    const WIKIDATA_GTIN_FIXTURE: &str = r#"{
        "results": {
            "bindings": [
                {
                    "item": { "type": "uri", "value": "http://www.wikidata.org/entity/Q12345" },
                    "itemLabel": { "type": "literal", "value": "Nutella 400g" },
                    "itemDescription": { "type": "literal", "value": "hazelnut spread" }
                }
            ]
        }
    }"#;

    #[test]
    fn parses_open_facts_product_and_search() {
        let p = parse_open_facts_product(
            OFF_PRODUCT_FIXTURE,
            OpenFactsDb::Food,
            "https://world.openfoodfacts.org/api/v2/product/3017620422003.json",
        )
        .expect("product parsed");
        assert_eq!(p.code.as_deref(), Some("3017620422003"));
        assert_eq!(p.name, "Nutella");
        assert_eq!(p.brands.as_deref(), Some("Ferrero"));
        assert_eq!(p.nutriscore_grade.as_deref(), Some("e"));
        assert_eq!(p.source_db, "open-food-facts");

        let list = parse_open_facts_search(
            OFF_SEARCH_FIXTURE,
            OpenFactsDb::Food,
            "https://world.openfoodfacts.org/cgi/search.pl",
            10,
        );
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Organic Oat Milk");
        assert_eq!(list[1].brands.as_deref(), Some("Minor Figures"));
    }

    #[test]
    fn parses_open_prices_and_converts_fx() {
        let prices = parse_open_prices_response(OPEN_PRICES_FIXTURE, OPEN_PRICES_API_URL, 10);
        assert_eq!(prices.len(), 1);
        assert_eq!(prices[0].currency, "EUR");
        assert_eq!(prices[0].source, "open-prices-odbl");
        assert_eq!(prices[0].location_name.as_deref(), Some("Carrefour Market"));

        // v1 fallback
        let fx = parse_frankfurter_fx(FRANKFURTER_FIXTURE).expect("fx v1 parsed");
        assert_eq!(fx.base, "USD");
        assert_eq!(fx.convert(10.0, "EUR"), Some(9.2));
        // Convert 9.2 EUR -> USD via USD base rates
        assert_eq!(fx.convert_between(9.2, "EUR", "USD"), Some(10.0));
        assert_eq!(fx.convert_between(3.49, "EUR", "EUR"), Some(3.49));

        // v2 array
        let fx_v2 = parse_frankfurter_fx(FRANKFURTER_V2_FIXTURE).expect("fx v2 array parsed");
        assert_eq!(fx_v2.base, "USD");
        assert_eq!(fx_v2.date.as_deref(), Some("2026-12-20"));
        assert_eq!(fx_v2.convert(10.0, "EUR"), Some(9.2));
        assert_eq!(fx_v2.convert(10.0, "GBP"), Some(7.9));
        assert_eq!(fx_v2.convert(10.0, "INR"), Some(845.0));

        // v2 single object
        let fx_pair = parse_frankfurter_fx(
            r#"{"date":"2026-12-20","base":"eur","quote":"usd","rate":1.087}"#,
        )
        .expect("fx v2 pair parsed");
        assert_eq!(fx_pair.base, "EUR");
        assert_eq!(fx_pair.date.as_deref(), Some("2026-12-20"));
        assert_eq!(fx_pair.rates.get("USD").copied(), Some(1.087));

        // v2 skips invalid rates and mismatched base
        let fx_filtered = parse_frankfurter_fx(
            r#"[
                {"date":"2026-12-20","base":"USD","quote":"BAD","rate":-1.0},
                {"date":"2026-12-20","base":"USD","quote":"EUR","rate":0.92},
                {"date":"2026-12-20","base":"GBP","quote":"JPY","rate":195.0}
            ]"#,
        )
        .expect("fx v2 filtered parsed");
        assert_eq!(fx_filtered.base, "USD");
        assert_eq!(fx_filtered.rates.len(), 1);
        assert_eq!(fx_filtered.rates.get("EUR").copied(), Some(0.92));
        assert!(parse_frankfurter_fx("[]").is_none());
        assert!(
            parse_frankfurter_fx(r#"{"date":"2026-12-20","base":"USD","quote":"EUR","rate":0}"#)
                .is_none()
        );
    }

    #[test]
    fn detects_gated_marketplaces_honestly() {
        for gated in [
            "https://www.amazon.com/dp/B012345678",
            "amazon.in",
            "https://www.walmart.com/ip/123",
            "target.com",
            "https://www.ebay.co.uk/itm/999",
            "https://www.flipkart.com/product/p/itm",
            "https://www.aliexpress.com/item/123.html",
            "https://shopping.google.com/product/1",
        ] {
            let diag = detect_gated_marketplace(gated);
            assert!(diag.is_some(), "expected gated diagnostic for {gated}");
            let d = diag.unwrap();
            assert!(d.status == "blocked_waf" || d.status == "captcha_required");
        }
        assert!(detect_gated_marketplace("https://world.openfoodfacts.org").is_none());
        assert!(detect_gated_marketplace("nutella 400g").is_none());
    }

    #[test]
    fn builds_flight_and_train_comparison_deep_links() {
        let flights = build_flight_comparison_links("SFO to LHR", Some("usd"));
        assert_eq!(flights.len(), 3);
        assert!(flights.iter().all(|l| l.source_type == "comparison_link"));
        assert!(flights[0].url.contains("google.com/travel/flights"));
        assert!(flights[0].url.contains("curr=USD"));

        let trains = build_train_comparison_links("London to Paris", Some("GBP"));
        assert_eq!(trains.len(), 3);
        assert!(trains.iter().all(|l| l.source_type == "comparison_link"));
        assert!(trains[0].url.contains("thetrainline.com"));
        assert!(trains[1].url.contains("rome2rio.com"));
    }

    #[test]
    fn wikidata_gtin_sparql_sanitizes_and_parses() {
        let sparql = build_wikidata_gtin_sparql("301-7620422003\" } UNION {");
        assert!(sparql.contains("wdt:P3962 \"3017620422003\""));
        assert!(!sparql.contains("UNION"));

        let matches = parse_wikidata_gtin_response(WIKIDATA_GTIN_FIXTURE, "3017620422003");
        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].label.as_deref(), Some("Nutella 400g"));
    }

    #[tokio::test]
    async fn search_shop_barcode_aggregates_and_converts_currency() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json("world.openfoodfacts.org", OFF_PRODUCT_FIXTURE)
                .with_json("world.openproductsfacts.org", r#"{"status":0}"#)
                .with_json("world.openbeautyfacts.org", r#"{"status":0}"#)
                .with_json("world.openpetfoodfacts.org", r#"{"status":0}"#)
                .with_json("prices.openfoodfacts.org", OPEN_PRICES_FIXTURE)
                .with_json("query.wikidata.org", WIKIDATA_GTIN_FIXTURE)
                .with_json("api.frankfurter.dev", FRANKFURTER_V2_FIXTURE),
        );
        let report = search_shop(
            mock.clone(),
            ShopQuery::new("3017620422003", ShopKind::Barcode).with_currency("USD"),
        )
        .await
        .expect("shop barcode");

        assert_eq!(report.products.len(), 1);
        assert_eq!(report.prices.len(), 1);
        assert_eq!(report.wikidata_matches.len(), 1);
        assert_eq!(report.prices[0].converted_currency.as_deref(), Some("USD"));
        assert!(report.prices[0].converted_price.is_some());
        assert!(report.fx_used.is_some());
        mock.assert_no_fallbacks();
    }

    #[tokio::test]
    async fn search_shop_flights_and_gated_marketplace() {
        let mock = Arc::new(MockFetcher::new());
        let flight_report = search_shop(
            mock.clone(),
            ShopQuery::new("DEL to DXB", ShopKind::Flights),
        )
        .await
        .expect("flights");
        assert_eq!(flight_report.comparison_links.len(), 3);
        assert!(flight_report.products.is_empty());

        let gated_report = search_shop(
            mock,
            ShopQuery::new("https://www.amazon.com/dp/B000123", ShopKind::Product),
        )
        .await
        .expect("gated");
        assert_eq!(gated_report.diagnostics.len(), 1);
        assert!(gated_report.products.is_empty());
    }

    #[test]
    fn open_products_facts_decodes_html_entities() {
        let json = r#"{
            "products": [{
                "code": "123456",
                "product_name": "MacBook Pro 13&quot; &amp; Air&#39;s",
                "brands": "Apple &amp; Co&quot;",
                "categories": "Laptops &amp; Computers &amp;lt;Refurbished&amp;gt;"
            }]
        }"#;
        let items = parse_open_facts_search(
            json,
            OpenFactsDb::Products,
            "https://world.openproductsfacts.org/cgi/search.pl?search_terms=laptop&json=1",
            10,
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].name, "MacBook Pro 13\" & Air's");
        assert_eq!(items[0].brands.as_deref(), Some("Apple & Co\""));
        assert_eq!(
            items[0].categories.as_deref(),
            Some("Laptops & Computers &lt;Refurbished&gt;")
        );
    }

    #[tokio::test]
    async fn search_shop_limit_zero_short_circuits_without_fetching() {
        struct PanicFetcher;
        #[async_trait::async_trait]
        impl Fetcher for PanicFetcher {
            async fn fetch(&self, _req: FetchRequest) -> bs_core::Result<bs_core::FetchResponse> {
                panic!("must not fetch when limit == 0");
            }
        }

        let report = search_shop(
            Arc::new(PanicFetcher),
            ShopQuery::new("coffee", ShopKind::Product).with_limit(0),
        )
        .await
        .expect("limit 0 returns empty report");
        assert!(report.products.is_empty());
        assert!(report.prices.is_empty());
        assert!(report.warnings.is_empty());
    }

    #[test]
    fn builds_jlcsearch_url_and_comparison_link() {
        assert_eq!(
            build_jlcsearch_url("esp32 s3", "microcontrollers", 20),
            "https://jlcsearch.tscircuit.com/microcontrollers/list.json?search=esp32%20s3&limit=20"
        );
        assert_eq!(
            build_jlcsearch_url("10k", "../bad", 100),
            "https://jlcsearch.tscircuit.com/components/list.json?search=10k&limit=50"
        );
        assert_eq!(
            build_jlcsearch_url("", "", 0),
            "https://jlcsearch.tscircuit.com/components/list.json?limit=1"
        );

        let link = build_jlcsearch_comparison_link("STM32F4", "microcontrollers");
        assert_eq!(link.provider, "JLCSearch");
        assert_eq!(link.source_type, "comparison_link");
        assert!(link.url.starts_with(JLCSEARCH_BASE_URL));
        assert!(link.url.contains("STM32F4"));
    }

    #[test]
    fn regional_fx_and_gated_marketplace_edge_cases() {
        let mut rates = std::collections::BTreeMap::new();
        rates.insert("EUR".to_string(), 0.92);
        rates.insert("INR".to_string(), 83.5);
        rates.insert("BAD".to_string(), 0.0);
        rates.insert("NAN".to_string(), f64::NAN);
        let fx = FxRates {
            base: "USD".to_string(),
            date: Some("2026-12-29".to_string()),
            rates,
        };

        assert_eq!(fx.convert_between(92.0, "eur", "inr"), Some(8350.0));
        assert_eq!(fx.convert_between(92.0, "EUR", "USD"), Some(100.0));
        assert_eq!(fx.convert_between(10.0, "BAD", "USD"), None);
        assert_eq!(fx.convert_between(10.0, "USD", "NAN"), None);
        assert_eq!(fx.convert_between(f64::INFINITY, "USD", "EUR"), None);
        assert_eq!(fx.convert_between(10.0, "USD", "ZZZ"), None);

        for regional in [
            "https://www.amazon.co.jp/dp/B012345678",
            "https://www.ebay.de/itm/123456",
            "sub.flipkart.com",
        ] {
            assert!(
                detect_gated_marketplace(regional).is_some(),
                "expected regional marketplace gated: {regional}"
            );
        }
    }
}
