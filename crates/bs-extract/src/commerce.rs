//! Exact fixed-point currency math, unit pricing, structured merchant product
//! extractors (Schema.org JSON-LD, Shopify, WooCommerce), and offer matching.

use std::cmp::Ordering;
use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::Url;

use crate::markdown_fmt::resolve_url;
use crate::parser::Document;
use crate::presets::{ExtractionPreset, extract_preset};

/// Exact fixed-point monetary amount avoiding `f64` rounding errors.
///
/// The value represented is `amount_minor * 10^(-scale)` in `currency`
/// (uppercase ISO 4217 code, defaulting to `"USD"` when omitted).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Money {
    /// Amount expressed in integer minor units (for example, cents for USD).
    pub amount_minor: i64,
    /// Number of fractional decimal digits (0 for JPY/KRW, 2 for USD/EUR/GBP/INR).
    pub scale: u8,
    /// Uppercase ISO 4217 currency code.
    pub currency: String,
}

impl Money {
    /// Creates a new [`Money`] value, normalizing `currency` to uppercase ISO 4217.
    #[must_use]
    pub fn new(amount_minor: i64, scale: u8, currency: &str) -> Self {
        Self {
            amount_minor,
            scale,
            currency: normalize_currency(Some(currency)),
        }
    }

    /// Returns `true` when the monetary amount is exactly zero.
    #[must_use]
    pub const fn is_zero(&self) -> bool {
        self.amount_minor == 0
    }

    /// Returns the amount as an `f64` in major currency units for display or cross-currency sorting.
    #[must_use]
    #[allow(clippy::cast_precision_loss)]
    pub fn to_major_f64(&self) -> f64 {
        let divisor = 10_f64.powi(i32::from(self.scale));
        (self.amount_minor as f64) / divisor
    }

    /// Compares two [`Money`] values exactly when they share the same currency.
    #[must_use]
    pub fn cmp_same_currency(&self, other: &Self) -> Option<Ordering> {
        if !self.currency.eq_ignore_ascii_case(&other.currency) {
            return None;
        }
        let target_scale = self.scale.max(other.scale);
        let lhs = scale_minor_i128(self.amount_minor, self.scale, target_scale)?;
        let rhs = scale_minor_i128(other.amount_minor, other.scale, target_scale)?;
        Some(lhs.cmp(&rhs))
    }

    /// Adds two [`Money`] values of the same currency, normalizing scale with checked integer math.
    ///
    /// Returns `None` if the currencies differ or arithmetic overflows.
    #[must_use]
    pub fn checked_add(&self, other: &Self) -> Option<Self> {
        if !self.currency.eq_ignore_ascii_case(&other.currency) {
            return None;
        }
        let target_scale = self.scale.max(other.scale);
        let lhs = scale_minor(self.amount_minor, self.scale, target_scale)?;
        let rhs = scale_minor(other.amount_minor, other.scale, target_scale)?;
        let sum = lhs.checked_add(rhs)?;
        Some(Self {
            amount_minor: sum,
            scale: target_scale,
            currency: self.currency.to_ascii_uppercase(),
        })
    }

    /// Converts this amount to `target_currency` using `rate`, rounding half-away-from-zero
    /// into `i64` minor units and respecting zero-decimal currencies such as `JPY` and `KRW`.
    #[must_use]
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn convert_with_rate(&self, rate: f64, target_currency: &str) -> Option<Self> {
        if !rate.is_finite() || rate <= 0.0 {
            return None;
        }
        let currency = normalize_currency(Some(target_currency));
        let target_scale = currency_default_scale(&currency);
        let exponent = i32::from(target_scale) - i32::from(self.scale);
        let scaled = (self.amount_minor as f64) * rate * 10_f64.powi(exponent);
        if !scaled.is_finite() {
            return None;
        }
        let rounded = scaled.round();
        if rounded < (i64::MIN as f64) || rounded >= (i64::MAX as f64) {
            return None;
        }
        Some(Self {
            amount_minor: rounded as i64,
            scale: target_scale,
            currency,
        })
    }

    /// Formats the money value for human display with currency symbol or ISO code and thousands separators.
    #[must_use]
    pub fn format_display(&self) -> String {
        let neg = self.amount_minor < 0;
        let abs = self.amount_minor.unsigned_abs();
        let divisor = 10_u128.pow(u32::from(self.scale));
        let int_part = u128::from(abs) / divisor;
        let frac_part = u128::from(abs) % divisor;

        let int_str = format_with_commas(int_part);
        let num_str = if self.scale == 0 {
            int_str
        } else {
            let width = usize::from(self.scale);
            format!("{int_str}.{frac_part:0width$}")
        };

        let sign = if neg { "-" } else { "" };
        match self.currency.as_str() {
            "USD" => format!("{sign}${num_str}"),
            "EUR" => format!("{sign}€{num_str}"),
            "GBP" => format!("{sign}£{num_str}"),
            "INR" => format!("{sign}₹{num_str}"),
            "JPY" => format!("{sign}¥{num_str}"),
            "KRW" => format!("{sign}₩{num_str}"),
            code => format!("{sign}{code} {num_str}"),
        }
    }
}

/// Parses a monetary string using strict checked integer arithmetic (no `f64`).
///
/// Supports currency symbols (`$`, `€`, `₹`, `£`, `¥`, `₩`, `C$`, `A$`, `HK$`, `S$`, `NZ$`, `R$`),
/// leading or trailing ISO 4217 codes (`"USD 29.99"`, `"49.90 EUR"`), and both US (`1,299.99`)
/// and European (`49,50`, `1.299,50`) separators.
#[must_use]
pub fn parse_money(raw: &str, default_currency: Option<&str>) -> Option<Money> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    let mut s = trimmed;
    let mut negative = false;

    if let Some(rest) = s.strip_prefix('-').or_else(|| s.strip_prefix('−')) {
        negative = true;
        s = rest.trim_start();
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest.trim_start();
    }

    let mut detected_currency: Option<String> = None;

    // Leading multi-char / single-char currency symbols.
    if let Some((code, rest)) = strip_leading_currency(s) {
        detected_currency = Some(code.to_owned());
        s = rest.trim_start();
    }

    // Handle sign placed after currency symbol (e.g. "$-12.50" or "USD -12.50").
    if let Some(rest) = s.strip_prefix('-').or_else(|| s.strip_prefix('−')) {
        negative = true;
        s = rest.trim_start();
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest.trim_start();
    }

    // Trailing ISO code or symbol.
    if detected_currency.is_none()
        && let Some((code, rest)) = strip_trailing_currency(s)
    {
        detected_currency = Some(code.to_owned());
        s = rest.trim_end();
    }

    let currency = detected_currency.unwrap_or_else(|| normalize_currency(default_currency));

    // Extract contiguous numeric token (digits, '.', ',', ASCII whitespace/NBSP).
    let num_str: String = s
        .chars()
        .take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ','))
        .collect();
    if num_str.is_empty() {
        return None;
    }

    // Verify any remaining suffix is empty or a trailing currency code/symbol already ignored.
    let remainder = s[num_str.len()..].trim();
    if !remainder.is_empty() {
        let only_code = remainder.len() == 3 && remainder.chars().all(|c| c.is_ascii_alphabetic());
        if !only_code && !matches!(remainder, "$" | "€" | "£" | "₹" | "¥" | "₩") {
            return None;
        }
    }

    let (int_digits, frac_digits) = split_numeric_parts(&num_str)?;
    if int_digits.is_empty() && frac_digits.is_empty() {
        return None;
    }

    let scale = u8::try_from(frac_digits.len()).ok()?;
    if scale > 9 {
        return None;
    }

    let mut amount: i64 = 0;
    for b in int_digits.bytes().chain(frac_digits.bytes()) {
        let digit = i64::from(b - b'0');
        amount = amount.checked_mul(10)?.checked_add(digit)?;
    }

    if negative {
        amount = amount.checked_neg()?;
    }

    Some(Money {
        amount_minor: amount,
        scale,
        currency,
    })
}

/// Shipping cost classification for an offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShippingStatus {
    /// Explicitly free shipping (`0` cost).
    Free,
    /// Known non-zero shipping cost added to the base price.
    Calculated,
    /// Shipping cost was not provided or could not be added (e.g. currency mismatch).
    Unknown,
}

/// Condition classification for a product listing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemCondition {
    /// Brand-new item.
    New,
    /// Manufacturer- or seller-refurbished item.
    Refurbished,
    /// Used, open-box, or damaged item.
    Used,
    /// Condition could not be determined.
    Unknown,
}

/// Unit of measure for normalized unit-price calculations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnitMeasure {
    /// Kilograms.
    Kg,
    /// Grams.
    Gram,
    /// Liters.
    Liter,
    /// Milliliters.
    Milliliter,
    /// Individual item count.
    Count,
    /// Unknown or unrecognized unit.
    Unknown,
}

/// Normalized unit pricing derived from a total [`Money`] amount and quantity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnitPrice {
    /// Original measurement unit passed to [`compute_unit_price`].
    pub unit: UnitMeasure,
    /// Canonical primary unit cost (`per_100g` for grams, `per_kg` for kg, etc.).
    pub per_unit: Money,
    /// Normalized cost per 100 grams (for mass units).
    pub per_100g: Option<Money>,
    /// Normalized cost per kilogram (for mass units).
    pub per_kg: Option<Money>,
    /// Normalized cost per 100 milliliters (for volume units).
    pub per_100ml: Option<Money>,
    /// Normalized cost per liter (for volume units).
    pub per_l: Option<Money>,
    /// Normalized cost per single item (for count units).
    pub per_count: Option<Money>,
}

/// Computes the landed price (`base + shipping`) and its [`ShippingStatus`].
#[must_use]
pub fn compute_landed_price(base: &Money, shipping: Option<&Money>) -> (Money, ShippingStatus) {
    match shipping {
        None => (base.clone(), ShippingStatus::Unknown),
        Some(ship) if ship.amount_minor == 0 => (base.clone(), ShippingStatus::Free),
        Some(ship) if ship.amount_minor > 0 => match base.checked_add(ship) {
            Some(total) => (total, ShippingStatus::Calculated),
            None => (base.clone(), ShippingStatus::Unknown),
        },
        Some(_) => (base.clone(), ShippingStatus::Unknown),
    }
}

/// Computes normalized unit prices from `total`, positive finite `qty`, and `unit`.
///
/// Mass units normalize to both `per_100g` and `per_kg`; volume units normalize to
/// `per_100ml` and `per_l`; count units normalize to `per_count`.
#[must_use]
pub fn compute_unit_price(total: &Money, qty: f64, unit: UnitMeasure) -> Option<UnitPrice> {
    if !qty.is_finite() || qty <= 0.0 || unit == UnitMeasure::Unknown {
        return None;
    }
    let target_scale = total.scale.max(currency_default_scale(&total.currency));

    match unit {
        UnitMeasure::Gram => {
            let per_100g = scale_money_by_factor(total, 100.0 / qty, target_scale)?;
            let per_kg = scale_money_by_factor(total, 1000.0 / qty, target_scale)?;
            Some(UnitPrice {
                unit,
                per_unit: per_100g.clone(),
                per_100g: Some(per_100g),
                per_kg: Some(per_kg),
                per_100ml: None,
                per_l: None,
                per_count: None,
            })
        }
        UnitMeasure::Kg => {
            let per_kg = scale_money_by_factor(total, 1.0 / qty, target_scale)?;
            let per_100g = scale_money_by_factor(total, 0.1 / qty, target_scale)?;
            Some(UnitPrice {
                unit,
                per_unit: per_kg.clone(),
                per_100g: Some(per_100g),
                per_kg: Some(per_kg),
                per_100ml: None,
                per_l: None,
                per_count: None,
            })
        }
        UnitMeasure::Milliliter => {
            let per_100ml = scale_money_by_factor(total, 100.0 / qty, target_scale)?;
            let per_l = scale_money_by_factor(total, 1000.0 / qty, target_scale)?;
            Some(UnitPrice {
                unit,
                per_unit: per_100ml.clone(),
                per_100g: None,
                per_kg: None,
                per_100ml: Some(per_100ml),
                per_l: Some(per_l),
                per_count: None,
            })
        }
        UnitMeasure::Liter => {
            let per_l = scale_money_by_factor(total, 1.0 / qty, target_scale)?;
            let per_100ml = scale_money_by_factor(total, 0.1 / qty, target_scale)?;
            Some(UnitPrice {
                unit,
                per_unit: per_l.clone(),
                per_100g: None,
                per_kg: None,
                per_100ml: Some(per_100ml),
                per_l: Some(per_l),
                per_count: None,
            })
        }
        UnitMeasure::Count => {
            let per_count = scale_money_by_factor(total, 1.0 / qty, target_scale)?;
            Some(UnitPrice {
                unit,
                per_unit: per_count.clone(),
                per_100g: None,
                per_kg: None,
                per_100ml: None,
                per_l: None,
                per_count: Some(per_count),
            })
        }
        UnitMeasure::Unknown => None,
    }
}

/// Normalized structured merchant product offer extracted from JSON-LD, Shopify, or WooCommerce.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProductOffer {
    /// Product or variant title.
    pub title: String,
    /// Product brand or vendor name.
    pub brand: Option<String>,
    /// Global Trade Item Number (UPC/EAN/ISBN/GTIN-8/12/13/14).
    pub gtin: Option<String>,
    /// Manufacturer Part Number.
    pub mpn: Option<String>,
    /// Merchant SKU identifier.
    pub sku: Option<String>,
    /// Merchant display name or store hostname.
    pub merchant: Option<String>,
    /// Canonical product or offer URL.
    pub url: Option<String>,
    /// Listed base price.
    pub price: Money,
    /// Original / regular price when strictly greater than `price`.
    pub compare_at_price: Option<Money>,
    /// Extracted shipping price when available.
    pub shipping_price: Option<Money>,
    /// Shipping classification.
    pub shipping_status: ShippingStatus,
    /// Landed price (`price + shipping` when known and compatible).
    pub landed_price: Money,
    /// Item condition classification.
    pub condition: ItemCondition,
    /// Availability flag (`Some(true)` in stock, `Some(false)` out of stock, `None` unknown).
    pub in_stock: Option<bool>,
    /// Structured extractor source label (e.g. `"json_ld"`, `"shopify_json"`, `"woocommerce_json"`).
    pub source_format: String,
}

/// Match quality returned by [`match_offers`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MatchKind {
    /// Both offers share an identical normalized GTIN.
    ExactGtin,
    /// Both offers share an identical normalized MPN.
    ExactMpn,
    /// Token-level Jaccard title overlap in `(0.0, 1.0]`.
    TitleOverlap(f32),
    /// Offers do not share an identifier or title tokens.
    None,
}

/// Extracts Schema.org `Product` offers from HTML `<script type="application/ld+json">` blocks.
///
/// Supports top-level objects, arrays, `@graph` containers, `Offer`, `AggregateOffer`,
/// `UnitPriceSpecification`, `OfferShippingDetails`, availability URLs, and `itemCondition`.
#[must_use]
pub fn extract_json_ld_products(html: &str, page_url: &str) -> Vec<ProductOffer> {
    let doc = Document::parse(html.as_bytes(), page_url, Some("utf-8"));
    let json_ld = extract_preset(&doc, ExtractionPreset::JsonLd);
    let base_parsed = Url::parse(page_url).ok();
    let default_merchant = base_parsed
        .as_ref()
        .and_then(Url::host_str)
        .map(str::to_owned);

    let mut offers = Vec::new();
    if let Some(items) = json_ld.as_array() {
        for item in items {
            collect_json_ld_products(
                item,
                page_url,
                base_parsed.as_ref(),
                default_merchant.as_deref(),
                &mut offers,
            );
        }
    }
    offers
}

/// Extracts structured offers from Shopify `/products.json` or `/products/{handle}.json` payloads.
///
/// Detects active sales by populating `compare_at_price` only when strictly greater than `price`.
#[must_use]
pub fn extract_shopify_products_json(json_str: &str, store_base_url: &str) -> Vec<ProductOffer> {
    let Ok(val) = serde_json::from_str::<Value>(json_str) else {
        return Vec::new();
    };
    let base_parsed = Url::parse(store_base_url).ok();
    let merchant = base_parsed
        .as_ref()
        .and_then(Url::host_str)
        .map(str::to_owned);
    let trimmed_base = store_base_url.trim_end_matches('/');

    let mut products: Vec<&Value> = Vec::new();
    if let Some(arr) = val.get("products").and_then(Value::as_array) {
        products.extend(arr.iter());
    } else if let Some(single) = val.get("product").filter(|v| v.is_object()) {
        products.push(single);
    } else if val.is_object() && val.get("variants").is_some() {
        products.push(&val);
    }

    let mut offers = Vec::new();
    for product in products {
        let base_title = json_str_field(product, "title")
            .map(|s| decode_basic_entities(&s))
            .unwrap_or_default();
        if base_title.is_empty() {
            continue;
        }
        let brand = json_str_field(product, "vendor").filter(|s| !s.is_empty());
        let handle = json_str_field(product, "handle");
        let product_url = handle
            .as_deref()
            .filter(|h| !h.is_empty())
            .map(|h| format!("{trimmed_base}/products/{h}"));

        let Some(variants) = product.get("variants").and_then(Value::as_array) else {
            continue;
        };
        for variant in variants {
            let Some(price_raw) = json_value_to_string(variant.get("price")) else {
                continue;
            };
            let Some(price) = parse_money(&price_raw, Some("USD")) else {
                continue;
            };

            let compare_at_price = json_value_to_string(variant.get("compare_at_price"))
                .and_then(|s| parse_money(&s, Some(&price.currency)))
                .filter(|cp| cp.cmp_same_currency(&price) == Some(Ordering::Greater));

            let variant_title = json_str_field(variant, "title").map(|s| decode_basic_entities(&s));
            let title = match variant_title.as_deref() {
                Some(vt) if !vt.is_empty() && !vt.eq_ignore_ascii_case("Default Title") => {
                    format!("{base_title} - {vt}")
                }
                _ => base_title.clone(),
            };

            let url = product_url.as_ref().map(|pu| {
                if let Some(id) = json_value_to_string(variant.get("id")) {
                    format!("{pu}?variant={id}")
                } else {
                    pu.clone()
                }
            });

            let (landed_price, shipping_status) = compute_landed_price(&price, None);
            offers.push(ProductOffer {
                title,
                brand: brand.clone(),
                gtin: json_str_field(variant, "barcode").filter(|s| !s.is_empty()),
                mpn: None,
                sku: json_str_field(variant, "sku").filter(|s| !s.is_empty()),
                merchant: merchant.clone(),
                url,
                price,
                compare_at_price,
                shipping_price: None,
                shipping_status,
                landed_price,
                condition: ItemCondition::New,
                in_stock: variant.get("available").and_then(Value::as_bool),
                source_format: "shopify_json".to_owned(),
            });
        }
    }
    offers
}

/// Extracts structured offers from WooCommerce Store API (`/wp-json/wc/store/v1/products`) JSON.
///
/// Interprets `prices.price` and `prices.regular_price` using `prices.currency_minor_unit`
/// and `prices.currency_code`.
#[must_use]
pub fn extract_woocommerce_products_json(
    json_str: &str,
    store_base_url: &str,
) -> Vec<ProductOffer> {
    let Ok(val) = serde_json::from_str::<Value>(json_str) else {
        return Vec::new();
    };
    let base_parsed = Url::parse(store_base_url).ok();
    let merchant = base_parsed
        .as_ref()
        .and_then(Url::host_str)
        .map(str::to_owned);

    let items: Vec<&Value> = if let Some(arr) = val.as_array() {
        arr.iter().collect()
    } else if val.is_object() {
        vec![&val]
    } else {
        Vec::new()
    };

    let mut offers = Vec::new();
    for item in items {
        let Some(title) = json_str_field(item, "name")
            .map(|s| decode_basic_entities(&s))
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let Some(prices) = item.get("prices").and_then(Value::as_object) else {
            continue;
        };
        let currency = normalize_currency(prices.get("currency_code").and_then(Value::as_str));
        let scale = prices
            .get("currency_minor_unit")
            .and_then(Value::as_u64)
            .and_then(|u| u8::try_from(u).ok())
            .unwrap_or_else(|| currency_default_scale(&currency));

        let Some(price_minor) = prices
            .get("price")
            .and_then(json_value_as_i64)
            .filter(|&p| p >= 0)
        else {
            continue;
        };
        let price = Money::new(price_minor, scale, &currency);

        let compare_at_price = prices
            .get("regular_price")
            .and_then(json_value_as_i64)
            .map(|minor| Money::new(minor, scale, &currency))
            .filter(|rp| rp.cmp_same_currency(&price) == Some(Ordering::Greater));

        let brand = item
            .get("brands")
            .and_then(Value::as_array)
            .and_then(|arr| arr.first())
            .and_then(|b| json_str_field(b, "name"))
            .filter(|s| !s.is_empty());

        let url = json_str_field(item, "permalink")
            .and_then(|u| resolve_url(store_base_url, base_parsed.as_ref(), &u));

        let (landed_price, shipping_status) = compute_landed_price(&price, None);
        offers.push(ProductOffer {
            title,
            brand,
            gtin: None,
            mpn: None,
            sku: json_str_field(item, "sku").filter(|s| !s.is_empty()),
            merchant: merchant.clone(),
            url,
            price,
            compare_at_price,
            shipping_price: None,
            shipping_status,
            landed_price,
            condition: ItemCondition::New,
            in_stock: item.get("is_in_stock").and_then(Value::as_bool),
            source_format: "woocommerce_json".to_owned(),
        });
    }
    offers
}

/// Compares two [`ProductOffer`] entries by GTIN, then MPN, then title token Jaccard overlap.
#[must_use]
pub fn match_offers(a: &ProductOffer, b: &ProductOffer) -> MatchKind {
    if let (Some(ga), Some(gb)) = (
        a.gtin.as_deref().and_then(normalize_gtin),
        b.gtin.as_deref().and_then(normalize_gtin),
    ) && ga == gb
    {
        return MatchKind::ExactGtin;
    }

    if let (Some(ma), Some(mb)) = (
        a.mpn.as_deref().and_then(normalize_mpn),
        b.mpn.as_deref().and_then(normalize_mpn),
    ) && ma == mb
    {
        return MatchKind::ExactMpn;
    }

    let overlap = title_jaccard(&a.title, &b.title);
    if overlap > 0.0 {
        MatchKind::TitleOverlap(overlap)
    } else {
        MatchKind::None
    }
}

/// Sorts offers best-value first while strictly isolating `New` ahead of
/// `Refurbished`, `Used`, and `Unknown` conditions so used listings never falsely beat new prices.
pub fn sort_offers_best_value(offers: &mut [ProductOffer]) {
    offers.sort_by(|a, b| {
        condition_rank(a.condition)
            .cmp(&condition_rank(b.condition))
            .then_with(|| stock_rank(a.in_stock).cmp(&stock_rank(b.in_stock)))
            .then_with(|| {
                a.landed_price
                    .cmp_same_currency(&b.landed_price)
                    .unwrap_or_else(|| {
                        a.landed_price
                            .to_major_f64()
                            .total_cmp(&b.landed_price.to_major_f64())
                    })
            })
            .then_with(|| shipping_rank(a.shipping_status).cmp(&shipping_rank(b.shipping_status)))
            .then_with(|| a.title.cmp(&b.title))
    });
}

// ---------------------------------------------------------------------------
// Internal helpers
// ---------------------------------------------------------------------------

fn currency_default_scale(currency: &str) -> u8 {
    match currency.to_ascii_uppercase().as_str() {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX"
        | "VND" | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

fn normalize_currency(raw: Option<&str>) -> String {
    let cleaned = raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);
    match cleaned {
        Some(c) if c.len() == 3 && c.chars().all(|ch| ch.is_ascii_alphabetic()) => c,
        Some(c) => match c.as_str() {
            "$" => "USD".to_owned(),
            "€" => "EUR".to_owned(),
            "£" => "GBP".to_owned(),
            "₹" => "INR".to_owned(),
            "¥" => "JPY".to_owned(),
            "₩" => "KRW".to_owned(),
            _ => "USD".to_owned(),
        },
        None => "USD".to_owned(),
    }
}

fn scale_minor(amount: i64, from_scale: u8, to_scale: u8) -> Option<i64> {
    if from_scale == to_scale {
        return Some(amount);
    }
    let diff = u32::from(to_scale.checked_sub(from_scale)?);
    let factor = 10_i64.checked_pow(diff)?;
    amount.checked_mul(factor)
}

fn scale_minor_i128(amount: i64, from_scale: u8, to_scale: u8) -> Option<i128> {
    let val = i128::from(amount);
    if from_scale == to_scale {
        return Some(val);
    }
    let diff = u32::from(to_scale.checked_sub(from_scale)?);
    let factor = 10_i128.checked_pow(diff)?;
    val.checked_mul(factor)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn scale_money_by_factor(base: &Money, factor: f64, target_scale: u8) -> Option<Money> {
    if !factor.is_finite() || factor < 0.0 {
        return None;
    }
    let exponent = i32::from(target_scale) - i32::from(base.scale);
    let raw = (base.amount_minor as f64) * factor * 10_f64.powi(exponent);
    if !raw.is_finite() {
        return None;
    }
    let rounded = raw.round();
    if rounded < (i64::MIN as f64) || rounded >= (i64::MAX as f64) {
        return None;
    }
    Some(Money {
        amount_minor: rounded as i64,
        scale: target_scale,
        currency: base.currency.clone(),
    })
}

fn format_with_commas(n: u128) -> String {
    let s = n.to_string();
    let len = s.len();
    if len <= 3 {
        return s;
    }
    let mut out = String::with_capacity(len + (len - 1) / 3);
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (len - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

fn strip_leading_currency(s: &str) -> Option<(&'static str, &str)> {
    const SYMBOLS: &[(&str, &str)] = &[
        ("US$", "USD"),
        ("CA$", "CAD"),
        ("AU$", "AUD"),
        ("NZ$", "NZD"),
        ("HK$", "HKD"),
        ("SG$", "SGD"),
        ("C$", "CAD"),
        ("A$", "AUD"),
        ("S$", "SGD"),
        ("R$", "BRL"),
        ("$", "USD"),
        ("€", "EUR"),
        ("£", "GBP"),
        ("₹", "INR"),
        ("¥", "JPY"),
        ("₩", "KRW"),
        ("₫", "VND"),
        ("₪", "ILS"),
        ("₺", "TRY"),
        ("₽", "RUB"),
        ("₱", "PHP"),
        ("฿", "THB"),
    ];
    for &(sym, code) in SYMBOLS {
        if let Some(rest) = s.strip_prefix(sym) {
            return Some((code, rest));
        }
    }
    // 3-letter ISO prefix (e.g. "USD 29.99" or "EUR49,50").
    if s.len() >= 4 {
        let bytes = s.as_bytes();
        if bytes[0].is_ascii_alphabetic()
            && bytes[1].is_ascii_alphabetic()
            && bytes[2].is_ascii_alphabetic()
            && (bytes[3].is_ascii_whitespace() || bytes[3].is_ascii_digit())
        {
            let upper = s[..3].to_ascii_uppercase();
            if let Some(code) = known_iso_code(&upper) {
                return Some((code, &s[3..]));
            }
        }
    }
    None
}

fn strip_trailing_currency(s: &str) -> Option<(&'static str, &str)> {
    let trimmed = s.trim_end();
    for &(sym, code) in &[
        ("$", "USD"),
        ("€", "EUR"),
        ("£", "GBP"),
        ("₹", "INR"),
        ("¥", "JPY"),
        ("₩", "KRW"),
    ] {
        if let Some(rest) = trimmed.strip_suffix(sym) {
            return Some((code, rest));
        }
    }
    if trimmed.len() >= 4 {
        let split = trimmed.len() - 3;
        if trimmed.is_char_boundary(split) {
            let suffix = &trimmed[split..];
            let prefix = &trimmed[..split];
            if suffix.chars().all(|c| c.is_ascii_alphabetic())
                && prefix
                    .chars()
                    .last()
                    .is_some_and(|c| c.is_ascii_whitespace() || c.is_ascii_digit())
                && let Some(code) = known_iso_code(&suffix.to_ascii_uppercase())
            {
                return Some((code, prefix));
            }
        }
    }
    None
}

fn known_iso_code(upper: &str) -> Option<&'static str> {
    Some(match upper {
        "USD" => "USD",
        "EUR" => "EUR",
        "GBP" => "GBP",
        "INR" => "INR",
        "JPY" => "JPY",
        "KRW" => "KRW",
        "CAD" => "CAD",
        "AUD" => "AUD",
        "NZD" => "NZD",
        "SGD" => "SGD",
        "HKD" => "HKD",
        "CHF" => "CHF",
        "CNY" => "CNY",
        "SEK" => "SEK",
        "NOK" => "NOK",
        "DKK" => "DKK",
        "PLN" => "PLN",
        "BRL" => "BRL",
        "MXN" => "MXN",
        "ZAR" => "ZAR",
        "TRY" => "TRY",
        "AED" => "AED",
        "SAR" => "SAR",
        "ILS" => "ILS",
        "THB" => "THB",
        "PHP" => "PHP",
        "MYR" => "MYR",
        "IDR" => "IDR",
        "VND" => "VND",
        "TWD" => "TWD",
        "RUB" => "RUB",
        "CLP" => "CLP",
        "ISK" => "ISK",
        _ => return None,
    })
}

fn split_numeric_parts(num: &str) -> Option<(String, String)> {
    let last_dot = num.rfind('.');
    let last_comma = num.rfind(',');

    match (last_dot, last_comma) {
        (Some(d), Some(c)) => {
            let dec_pos = d.max(c);
            let int_part = digits_only(&num[..dec_pos]);
            let frac_part = digits_only(&num[dec_pos + 1..]);
            Some((int_part, frac_part))
        }
        (None, Some(c)) => {
            let comma_count = num.bytes().filter(|&b| b == b',').count();
            let after_len = num.len() - c - 1;
            if comma_count == 1 && (after_len == 1 || after_len == 2 || after_len > 3) {
                Some((digits_only(&num[..c]), digits_only(&num[c + 1..])))
            } else {
                Some((digits_only(num), String::new()))
            }
        }
        (Some(d), None) => {
            let dot_count = num.bytes().filter(|&b| b == b'.').count();
            if dot_count > 1 {
                Some((digits_only(num), String::new()))
            } else {
                Some((digits_only(&num[..d]), digits_only(&num[d + 1..])))
            }
        }
        (None, None) => Some((digits_only(num), String::new())),
    }
}

fn digits_only(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

fn collect_json_ld_products(
    val: &Value,
    page_url: &str,
    base_parsed: Option<&Url>,
    default_merchant: Option<&str>,
    out: &mut Vec<ProductOffer>,
) {
    match val {
        Value::Array(arr) => {
            for item in arr {
                collect_json_ld_products(item, page_url, base_parsed, default_merchant, out);
            }
        }
        Value::Object(map) => {
            if let Some(graph) = map.get("@graph") {
                collect_json_ld_products(graph, page_url, base_parsed, default_merchant, out);
            }
            if json_ld_has_type(val, "Product") {
                extract_product_node(val, page_url, base_parsed, default_merchant, out);
            }
        }
        _ => {}
    }
}

fn json_ld_has_type(val: &Value, target: &str) -> bool {
    match val.get("@type") {
        Some(Value::String(s)) => {
            s.eq_ignore_ascii_case(target)
                || s.rsplit('/')
                    .next()
                    .is_some_and(|t| t.eq_ignore_ascii_case(target))
        }
        Some(Value::Array(arr)) => arr.iter().any(|v| {
            v.as_str().is_some_and(|s| {
                s.eq_ignore_ascii_case(target)
                    || s.rsplit('/')
                        .next()
                        .is_some_and(|t| t.eq_ignore_ascii_case(target))
            })
        }),
        _ => false,
    }
}

fn extract_product_node(
    product: &Value,
    page_url: &str,
    base_parsed: Option<&Url>,
    default_merchant: Option<&str>,
    out: &mut Vec<ProductOffer>,
) {
    let title = json_str_field(product, "name")
        .map(|s| decode_basic_entities(&s))
        .unwrap_or_default();
    if title.is_empty() {
        return;
    }
    let brand = product.get("brand").and_then(|b| match b {
        Value::String(s) => Some(s.trim().to_owned()).filter(|s| !s.is_empty()),
        Value::Object(_) => json_str_field(b, "name").filter(|s| !s.is_empty()),
        _ => None,
    });
    let gtin = ["gtin14", "gtin13", "gtin12", "gtin8", "gtin"]
        .into_iter()
        .find_map(|k| json_str_field(product, k).filter(|s| !s.is_empty()));
    let mpn = json_str_field(product, "mpn").filter(|s| !s.is_empty());
    let product_sku = json_str_field(product, "sku").filter(|s| !s.is_empty());
    let product_url = json_str_field(product, "url")
        .and_then(|u| resolve_url(page_url, base_parsed, &u))
        .or_else(|| (!page_url.is_empty()).then(|| page_url.to_owned()));

    let Some(offers_val) = product.get("offers") else {
        return;
    };

    let offer_nodes: Vec<&Value> = match offers_val {
        Value::Array(arr) => arr.iter().collect(),
        Value::Object(_) => vec![offers_val],
        _ => return,
    };

    for offer in offer_nodes {
        let before = out.len();
        if json_ld_has_type(offer, "AggregateOffer") {
            if let Some(nested) = offer.get("offers").and_then(Value::as_array) {
                for sub in nested {
                    if let Some(parsed) = parse_json_ld_offer(
                        sub,
                        &title,
                        brand.as_deref(),
                        gtin.as_deref(),
                        mpn.as_deref(),
                        product_sku.as_deref(),
                        product_url.as_deref(),
                        page_url,
                        base_parsed,
                        default_merchant,
                    ) {
                        out.push(parsed);
                    }
                }
            }
            if out.len() == before
                && let Some(parsed) = parse_json_ld_offer(
                    offer,
                    &title,
                    brand.as_deref(),
                    gtin.as_deref(),
                    mpn.as_deref(),
                    product_sku.as_deref(),
                    product_url.as_deref(),
                    page_url,
                    base_parsed,
                    default_merchant,
                )
            {
                out.push(parsed);
            }
        } else if let Some(parsed) = parse_json_ld_offer(
            offer,
            &title,
            brand.as_deref(),
            gtin.as_deref(),
            mpn.as_deref(),
            product_sku.as_deref(),
            product_url.as_deref(),
            page_url,
            base_parsed,
            default_merchant,
        ) {
            out.push(parsed);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn parse_json_ld_offer(
    offer: &Value,
    title: &str,
    brand: Option<&str>,
    gtin: Option<&str>,
    mpn: Option<&str>,
    product_sku: Option<&str>,
    product_url: Option<&str>,
    page_url: &str,
    base_parsed: Option<&Url>,
    default_merchant: Option<&str>,
) -> Option<ProductOffer> {
    let currency_hint = json_str_field(offer, "priceCurrency").or_else(|| {
        offer
            .get("priceSpecification")
            .and_then(find_price_spec_currency)
    });

    let (price, spec_compare_at) = extract_offer_price(offer, currency_hint.as_deref())?;

    let high_price = json_value_to_string(offer.get("highPrice"))
        .and_then(|s| parse_money(&s, Some(&price.currency)))
        .filter(|hp| hp.cmp_same_currency(&price) == Some(Ordering::Greater));
    let compare_at_price = spec_compare_at
        .filter(|cp| cp.cmp_same_currency(&price) == Some(Ordering::Greater))
        .or(high_price);

    let shipping_price = extract_shipping_price(offer, &price.currency);
    let (landed_price, shipping_status) = compute_landed_price(&price, shipping_price.as_ref());

    let condition = json_str_field(offer, "itemCondition")
        .map_or(ItemCondition::Unknown, |c| parse_condition(&c));
    let in_stock = json_str_field(offer, "availability").and_then(|a| parse_availability(&a));
    let merchant = offer
        .get("seller")
        .and_then(|s| match s {
            Value::String(name) => Some(name.trim().to_owned()).filter(|n| !n.is_empty()),
            Value::Object(_) => json_str_field(s, "name").filter(|n| !n.is_empty()),
            _ => None,
        })
        .or_else(|| default_merchant.map(str::to_owned));
    let sku = json_str_field(offer, "sku")
        .filter(|s| !s.is_empty())
        .or_else(|| product_sku.map(str::to_owned));
    let url = json_str_field(offer, "url")
        .and_then(|u| resolve_url(page_url, base_parsed, &u))
        .or_else(|| product_url.map(str::to_owned));

    Some(ProductOffer {
        title: title.to_owned(),
        brand: brand.map(str::to_owned),
        gtin: gtin.map(str::to_owned),
        mpn: mpn.map(str::to_owned),
        sku,
        merchant,
        url,
        price,
        compare_at_price,
        shipping_price,
        shipping_status,
        landed_price,
        condition,
        in_stock,
        source_format: "json_ld".to_owned(),
    })
}

fn find_price_spec_currency(ps: &Value) -> Option<String> {
    match ps {
        Value::Object(_) => json_str_field(ps, "priceCurrency").filter(|s| !s.is_empty()),
        Value::Array(arr) => arr
            .iter()
            .find_map(|item| json_str_field(item, "priceCurrency").filter(|s| !s.is_empty())),
        _ => None,
    }
}

fn extract_offer_price(
    offer: &Value,
    currency_hint: Option<&str>,
) -> Option<(Money, Option<Money>)> {
    let direct = json_value_to_string(offer.get("price"))
        .or_else(|| json_value_to_string(offer.get("lowPrice")))
        .and_then(|raw| parse_money(&raw, currency_hint));

    let mut spec_price: Option<Money> = None;
    let mut compare_at: Option<Money> = None;

    if let Some(ps) = offer.get("priceSpecification") {
        let specs: Vec<&Value> = match ps {
            Value::Array(arr) => arr.iter().collect(),
            Value::Object(_) => vec![ps],
            _ => Vec::new(),
        };
        for spec in specs {
            let spec_curr =
                json_str_field(spec, "priceCurrency").or_else(|| currency_hint.map(str::to_owned));
            let val = json_value_to_string(spec.get("price"))
                .or_else(|| json_value_to_string(spec.get("minPrice")))
                .and_then(|s| parse_money(&s, spec_curr.as_deref()));
            let Some(money) = val else {
                continue;
            };
            let is_strikethrough = json_str_field(spec, "priceType").is_some_and(|pt| {
                let lower = pt.to_ascii_lowercase();
                lower.contains("listprice") || lower.contains("strikethrough")
            });
            if is_strikethrough {
                compare_at = Some(money);
            } else if spec_price.is_none() {
                spec_price = Some(money);
            }
        }
    }

    let price = direct.or(spec_price)?;
    Some((price, compare_at))
}

fn extract_shipping_price(offer: &Value, default_currency: &str) -> Option<Money> {
    let sd = offer.get("shippingDetails")?;
    let details = match sd {
        Value::Array(arr) => arr.first()?,
        Value::Object(_) => sd,
        _ => return None,
    };
    let rate = details.get("shippingRate")?;
    let currency = json_str_field(rate, "currency")
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| default_currency.to_owned());
    let val = json_value_to_string(rate.get("value"))?;
    parse_money(&val, Some(&currency))
}

fn parse_condition(raw: &str) -> ItemCondition {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("newcondition") || lower == "new" {
        ItemCondition::New
    } else if lower.contains("refurbished") {
        ItemCondition::Refurbished
    } else if lower.contains("used") || lower.contains("damaged") {
        ItemCondition::Used
    } else {
        ItemCondition::Unknown
    }
}

fn parse_availability(raw: &str) -> Option<bool> {
    let lower = raw.to_ascii_lowercase();
    if lower.contains("outofstock")
        || lower.contains("discontinued")
        || lower.contains("soldout")
        || lower.contains("backorder")
    {
        Some(false)
    } else if lower.contains("instock")
        || lower.contains("limitedavailability")
        || lower.contains("onlineonly")
        || lower.contains("instoreonly")
        || lower.contains("preorder")
    {
        Some(true)
    } else {
        None
    }
}

fn normalize_gtin(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(char::is_ascii_digit).collect();
    if digits.len() >= 8 {
        Some(digits)
    } else {
        None
    }
}

fn normalize_mpn(raw: &str) -> Option<String> {
    let cleaned = raw.trim().to_ascii_uppercase();
    (!cleaned.is_empty()).then_some(cleaned)
}

#[allow(clippy::cast_precision_loss)]
fn title_jaccard(a: &str, b: &str) -> f32 {
    let ta: HashSet<String> = tokenize_title(a);
    let tb: HashSet<String> = tokenize_title(b);
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    let inter = ta.intersection(&tb).count();
    let union = ta.union(&tb).count();
    if union == 0 {
        0.0
    } else {
        (inter as f32) / (union as f32)
    }
}

fn tokenize_title(s: &str) -> HashSet<String> {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|tok| tok.len() >= 2)
        .map(str::to_ascii_lowercase)
        .collect()
}

const fn condition_rank(c: ItemCondition) -> u8 {
    match c {
        ItemCondition::New => 0,
        ItemCondition::Refurbished => 1,
        ItemCondition::Used => 2,
        ItemCondition::Unknown => 3,
    }
}

const fn stock_rank(in_stock: Option<bool>) -> u8 {
    match in_stock {
        Some(true) | None => 0,
        Some(false) => 1,
    }
}

const fn shipping_rank(s: ShippingStatus) -> u8 {
    match s {
        ShippingStatus::Free => 0,
        ShippingStatus::Calculated => 1,
        ShippingStatus::Unknown => 2,
    }
}

fn json_str_field(obj: &Value, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .map(str::to_owned)
}

fn json_value_to_string(val: Option<&Value>) -> Option<String> {
    match val? {
        Value::String(s) => {
            let t = s.trim();
            (!t.is_empty()).then(|| t.to_owned())
        }
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

fn json_value_as_i64(val: &Value) -> Option<i64> {
    match val {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// Decodes common HTML named and numeric entities in a single pass without double-decoding.
#[must_use]
pub fn decode_basic_entities(input: &str) -> String {
    if !input.contains('&') {
        return input.to_string();
    }
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp_idx) = rest.find('&') {
        out.push_str(&rest[..amp_idx]);
        let after_amp = &rest[amp_idx + 1..];
        let Some(semi_idx) = after_amp.find(';') else {
            out.push('&');
            rest = after_amp;
            continue;
        };
        let entity = &after_amp[..semi_idx];
        let decoded_char = if let Some(hex) = entity
            .strip_prefix("#x")
            .or_else(|| entity.strip_prefix("#X"))
        {
            u32::from_str_radix(hex, 16).ok().and_then(char::from_u32)
        } else if let Some(dec) = entity.strip_prefix('#') {
            dec.parse::<u32>().ok().and_then(char::from_u32)
        } else {
            match entity {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" => Some('\''),
                "nbsp" => Some(' '),
                "mdash" => Some('\u{2014}'),
                "ndash" => Some('\u{2013}'),
                "hellip" => Some('\u{2026}'),
                "rsquo" => Some('\u{2019}'),
                "lsquo" => Some('\u{2018}'),
                "rdquo" => Some('\u{201D}'),
                "ldquo" => Some('\u{201C}'),
                _ => None,
            }
        };
        if let Some(ch) = decoded_char {
            out.push(ch);
            rest = &after_amp[semi_idx + 1..];
        } else {
            out.push('&');
            rest = after_amp;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_html_entities_in_product_titles() {
        assert_eq!(
            decode_basic_entities("MacBook Pro 13&quot; &amp; Air&#39;s"),
            "MacBook Pro 13\" & Air's"
        );
        // Single-pass decoding must NOT double-decode escaped entities.
        assert_eq!(decode_basic_entities("&amp;lt;"), "&lt;");
        assert_eq!(decode_basic_entities("&amp;quot;"), "&quot;");
        assert_eq!(decode_basic_entities("&amp;amp;"), "&amp;");
        // Numeric hex/dec and common typographic entities.
        assert_eq!(
            decode_basic_entities("A &#8211; B &#8212; C &#x27;D&#x27; &unknown;"),
            "A \u{2013} B \u{2014} C 'D' &unknown;"
        );
        // Unterminated ampersand left intact.
        assert_eq!(decode_basic_entities("Tom & Jerry"), "Tom & Jerry");
    }

    #[test]
    fn parses_money_across_currencies_and_formats() {
        assert_eq!(
            parse_money("$1,299.99", None),
            Some(Money::new(129_999, 2, "USD"))
        );
        assert_eq!(
            parse_money("€49,50", None),
            Some(Money::new(4_950, 2, "EUR"))
        );
        assert_eq!(
            parse_money("₹1,499", None),
            Some(Money::new(1_499, 0, "INR"))
        );
        assert_eq!(
            parse_money("£19.95", None),
            Some(Money::new(1_995, 2, "GBP"))
        );
        assert_eq!(
            parse_money("¥3000", None),
            Some(Money::new(3_000, 0, "JPY"))
        );
        assert_eq!(
            parse_money("USD 29.99", None),
            Some(Money::new(2_999, 2, "USD"))
        );
        assert_eq!(
            parse_money("49.90 EUR", None),
            Some(Money::new(4_990, 2, "EUR"))
        );
        assert_eq!(
            parse_money("1.299,50 EUR", None),
            Some(Money::new(129_950, 2, "EUR"))
        );
        assert_eq!(
            parse_money("-12.50", Some("USD")),
            Some(Money::new(-1_250, 2, "USD"))
        );
        assert_eq!(parse_money("", None), None);
        assert_eq!(parse_money("free", None), None);
    }

    #[test]
    fn formats_adds_and_converts_money() {
        let a = Money::new(129_999, 2, "USD");
        assert_eq!(a.format_display(), "$1,299.99");
        assert_eq!(Money::new(3_000, 0, "JPY").format_display(), "¥3,000");

        let b = Money::new(5, 0, "USD");
        assert_eq!(a.checked_add(&b), Some(Money::new(130_499, 2, "USD")));
        assert_eq!(a.checked_add(&Money::new(100, 2, "EUR")), None);

        // 10.00 USD * 150.255 = 1502.55 -> half-away-from-zero rounds to 1503 JPY (scale 0).
        let usd = Money::new(1_000, 2, "USD");
        let jpy = usd.convert_with_rate(150.255, "JPY").unwrap();
        assert_eq!(jpy, Money::new(1_503, 0, "JPY"));

        let eur = usd.convert_with_rate(0.923, "EUR").unwrap();
        assert_eq!(eur, Money::new(923, 2, "EUR"));
        assert_eq!(usd.convert_with_rate(-1.0, "EUR"), None);
    }

    #[test]
    fn computes_landed_and_unit_prices() {
        let base = Money::new(1_000, 2, "USD");
        let (landed, status) = compute_landed_price(&base, Some(&Money::new(0, 2, "USD")));
        assert_eq!(landed, base);
        assert_eq!(status, ShippingStatus::Free);

        let (landed, status) = compute_landed_price(&base, Some(&Money::new(499, 2, "USD")));
        assert_eq!(landed, Money::new(1_499, 2, "USD"));
        assert_eq!(status, ShippingStatus::Calculated);

        let (landed, status) = compute_landed_price(&base, None);
        assert_eq!(landed, base);
        assert_eq!(status, ShippingStatus::Unknown);

        let mass =
            compute_unit_price(&Money::new(500, 2, "USD"), 250.0, UnitMeasure::Gram).unwrap();
        assert_eq!(mass.per_100g, Some(Money::new(200, 2, "USD")));
        assert_eq!(mass.per_kg, Some(Money::new(2_000, 2, "USD")));

        let vol =
            compute_unit_price(&Money::new(400, 2, "USD"), 500.0, UnitMeasure::Milliliter).unwrap();
        assert_eq!(vol.per_100ml, Some(Money::new(80, 2, "USD")));
        assert_eq!(vol.per_l, Some(Money::new(800, 2, "USD")));

        let cnt =
            compute_unit_price(&Money::new(1_200, 2, "USD"), 4.0, UnitMeasure::Count).unwrap();
        assert_eq!(cnt.per_count, Some(Money::new(300, 2, "USD")));
        assert_eq!(compute_unit_price(&base, 0.0, UnitMeasure::Count), None);
    }

    #[test]
    fn extracts_json_ld_graph_and_aggregate_offer() {
        let html = r#"
        <html><head>
        <script type="application/ld+json">
        {
          "@context": "https://schema.org",
          "@graph": [
            {
              "@type": "Product",
              "name": "Beast Headphones",
              "brand": {"@type": "Brand", "name": "BeastAudio"},
              "gtin13": "0123456789012",
              "mpn": "BA-100",
              "offers": {
                "@type": "AggregateOffer",
                "lowPrice": "199.99",
                "highPrice": "249.99",
                "priceCurrency": "USD",
                "availability": "https://schema.org/InStock",
                "itemCondition": "https://schema.org/NewCondition",
                "shippingDetails": {
                  "@type": "OfferShippingDetails",
                  "shippingRate": {"@type": "MonetaryAmount", "value": "9.99", "currency": "USD"}
                },
                "seller": {"@type": "Organization", "name": "AudioMart"}
              }
            },
            {
              "@type": "Product",
              "name": "Compact Lamp",
              "sku": "LAMP-1",
              "offers": {
                "@type": "Offer",
                "url": "/lamp",
                "priceSpecification": {
                  "@type": "UnitPriceSpecification",
                  "price": "45.00",
                  "priceCurrency": "EUR"
                },
                "availability": "https://schema.org/OutOfStock",
                "itemCondition": "https://schema.org/UsedCondition"
              }
            }
          ]
        }
        </script>
        </head><body></body></html>"#;

        let offers = extract_json_ld_products(html, "https://shop.example.com/p/headphones");
        assert_eq!(offers.len(), 2);

        let first = &offers[0];
        assert_eq!(first.title, "Beast Headphones");
        assert_eq!(first.brand.as_deref(), Some("BeastAudio"));
        assert_eq!(first.gtin.as_deref(), Some("0123456789012"));
        assert_eq!(first.mpn.as_deref(), Some("BA-100"));
        assert_eq!(first.price, Money::new(19_999, 2, "USD"));
        assert_eq!(first.compare_at_price, Some(Money::new(24_999, 2, "USD")));
        assert_eq!(first.shipping_price, Some(Money::new(999, 2, "USD")));
        assert_eq!(first.shipping_status, ShippingStatus::Calculated);
        assert_eq!(first.landed_price, Money::new(20_998, 2, "USD"));
        assert_eq!(first.condition, ItemCondition::New);
        assert_eq!(first.in_stock, Some(true));
        assert_eq!(first.merchant.as_deref(), Some("AudioMart"));

        let second = &offers[1];
        assert_eq!(second.title, "Compact Lamp");
        assert_eq!(second.price, Money::new(4_500, 2, "EUR"));
        assert_eq!(second.url.as_deref(), Some("https://shop.example.com/lamp"));
        assert_eq!(second.condition, ItemCondition::Used);
        assert_eq!(second.in_stock, Some(false));
    }

    #[test]
    fn extracts_shopify_and_woocommerce_sales() {
        let shopify = r#"{
          "products": [{
            "title": "Coffee Grinder",
            "handle": "coffee-grinder",
            "vendor": "RoastCo",
            "variants": [
              {
                "id": 101,
                "title": "Black",
                "sku": "CG-BLK",
                "barcode": "4006381333931",
                "price": "89.00",
                "compare_at_price": "119.00",
                "available": true
              },
              {
                "id": 102,
                "title": "Default Title",
                "price": "89.00",
                "compare_at_price": "89.00",
                "available": false
              }
            ]
          }]
        }"#;
        let s_offers = extract_shopify_products_json(shopify, "https://roast.example");
        assert_eq!(s_offers.len(), 2);
        assert_eq!(s_offers[0].title, "Coffee Grinder - Black");
        assert_eq!(
            s_offers[0].compare_at_price,
            Some(Money::new(11_900, 2, "USD"))
        );
        assert_eq!(
            s_offers[0].url.as_deref(),
            Some("https://roast.example/products/coffee-grinder?variant=101")
        );
        // Equal compare_at_price is not a sale.
        assert_eq!(s_offers[1].title, "Coffee Grinder");
        assert_eq!(s_offers[1].compare_at_price, None);
        assert_eq!(s_offers[1].in_stock, Some(false));

        let woo = r#"[{
          "name": "Mechanical Keyboard &amp; Keycaps",
          "sku": "KB-87",
          "permalink": "https://woo.example/product/kb-87/",
          "is_in_stock": true,
          "brands": [{"name": "KeyCraft"}],
          "prices": {
            "price": "7999",
            "regular_price": "9999",
            "currency_code": "GBP",
            "currency_minor_unit": 2
          }
        }]"#;
        let w_offers = extract_woocommerce_products_json(woo, "https://woo.example");
        assert_eq!(w_offers.len(), 1);
        assert_eq!(w_offers[0].title, "Mechanical Keyboard & Keycaps");
        assert_eq!(w_offers[0].price, Money::new(7_999, 2, "GBP"));
        assert_eq!(
            w_offers[0].compare_at_price,
            Some(Money::new(9_999, 2, "GBP"))
        );
        assert_eq!(w_offers[0].brand.as_deref(), Some("KeyCraft"));
        assert_eq!(w_offers[0].source_format, "woocommerce_json");
    }

    #[test]
    fn matches_and_sorts_isolating_conditions() {
        let mk = |title: &str,
                  gtin: Option<&str>,
                  mpn: Option<&str>,
                  cents: i64,
                  cond: ItemCondition| {
            let price = Money::new(cents, 2, "USD");
            ProductOffer {
                title: title.to_owned(),
                brand: None,
                gtin: gtin.map(str::to_owned),
                mpn: mpn.map(str::to_owned),
                sku: None,
                merchant: None,
                url: None,
                landed_price: price.clone(),
                price,
                compare_at_price: None,
                shipping_price: None,
                shipping_status: ShippingStatus::Unknown,
                condition: cond,
                in_stock: Some(true),
                source_format: "test".to_owned(),
            }
        };

        let a = mk(
            "Sony WH-1000XM5 Headphones",
            Some("027242923232"),
            Some("XM5"),
            35_000,
            ItemCondition::New,
        );
        let b = mk(
            "WH1000XM5 Wireless",
            Some("027242923232"),
            None,
            32_000,
            ItemCondition::New,
        );
        let c = mk(
            "Different Name",
            None,
            Some("xm5"),
            25_000,
            ItemCondition::Refurbished,
        );
        let d = mk(
            "Sony WH-1000XM5 Black",
            None,
            None,
            20_000,
            ItemCondition::Used,
        );

        assert_eq!(match_offers(&a, &b), MatchKind::ExactGtin);
        assert_eq!(match_offers(&a, &c), MatchKind::ExactMpn);
        match match_offers(&a, &d) {
            MatchKind::TitleOverlap(score) => assert!(score > 0.3 && score < 1.0),
            other => panic!("expected TitleOverlap, got {other:?}"),
        }

        let mut list = vec![d, c, a, b];
        sort_offers_best_value(&mut list);
        assert_eq!(list[0].price, Money::new(32_000, 2, "USD"));
        assert_eq!(list[0].condition, ItemCondition::New);
        assert_eq!(list[1].price, Money::new(35_000, 2, "USD"));
        assert_eq!(list[1].condition, ItemCondition::New);
        assert_eq!(list[2].condition, ItemCondition::Refurbished);
        assert_eq!(list[3].condition, ItemCondition::Used);
    }
}
