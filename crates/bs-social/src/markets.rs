// SPDX-License-Identifier: AGPL-3.0-only
#![forbid(unsafe_code)]
//! Zero-key global markets, central banks, filings, crypto, DeFi, prediction,
//! trade, commodities, sanctions, and macro source router (`bs markets`).
//!
//! Covers 70 country/jurisdiction codes across all 6 regions (`global`,
//! `americas`, `europe`, `asia-pacific`, `middle-east`, `africa`) with honest
//! HTTPS endpoints, required `Accept` / `User-Agent` headers, character-encoding
//! hints (e.g. `windows-1251` for Bank of Russia), and rate-limit caveats
//! (e.g. IMF PortWatch HTTP-200 soft-429 responses and SEC EDGAR 10 req/s cap).
//!
//! Zero mandatory API keys. Every [`MarketsReport`] carries
//! [`MARKETS_DISCLAIMER`].

use std::collections::BTreeSet;
use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Mandatory non-financial / non-legal / non-sanctions-compliance disclaimer
/// embedded in every [`MarketsReport`].
pub const MARKETS_DISCLAIMER: &str = "Informational public market and trade data only. Not financial, investment, legal, or sanctions-compliance advice.";

/// Default maximum sources returned by [`route_markets`] when callers construct
/// [`MarketsQuery::default`].
pub const DEFAULT_MARKETS_LIMIT: usize = 25;

/// Geographic region grouping for global market data sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MarketRegion {
    /// Global or intergovernmental data sources.
    Global,
    /// North, Central, and South America.
    Americas,
    /// European Union, UK, and wider Europe.
    Europe,
    /// East, South, Southeast Asia, and Oceania.
    AsiaPacific,
    /// Middle East and Levant.
    MiddleEast,
    /// Sub-Saharan and North Africa.
    Africa,
}

impl MarketRegion {
    /// All supported [`MarketRegion`] variants in canonical order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::Global,
            Self::Americas,
            Self::Europe,
            Self::AsiaPacific,
            Self::MiddleEast,
            Self::Africa,
        ]
    }

    /// Canonical kebab-case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Americas => "americas",
            Self::Europe => "europe",
            Self::AsiaPacific => "asia-pacific",
            Self::MiddleEast => "middle-east",
            Self::Africa => "africa",
        }
    }

    /// Parses a region slug or common alias.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let norm = input.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match norm.as_str() {
            "global" | "world" | "intl" | "international" => Some(Self::Global),
            "americas" | "america" | "latam" | "na" => Some(Self::Americas),
            "europe" | "eu" | "emea" => Some(Self::Europe),
            "asia-pacific" | "asiapacific" | "apac" | "asia" | "oceania" => Some(Self::AsiaPacific),
            "middle-east" | "middleeast" | "mena" | "gcc" => Some(Self::MiddleEast),
            "africa" => Some(Self::Africa),
            _ => None,
        }
    }
}

impl fmt::Display for MarketRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for MarketRegion {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            format!(
                "unknown market region '{s}'; expected one of: global, americas, europe, asia-pacific, middle-east, africa"
            )
        })
    }
}

/// Functional category for global market and trade sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MarketCategory {
    /// Central bank policy rates, exchange rates, and SDMX feeds.
    CentralBanks,
    /// Equity identifiers, symbol directories, and exchange statistics.
    Equities,
    /// Corporate filings and entity identifier registries.
    Filings,
    /// Public spot, derivatives, and orderbook tickers for digital assets.
    Crypto,
    /// Decentralized finance TVL, stablecoin, and yield aggregators.
    Defi,
    /// Public prediction market metadata and orderbooks.
    Prediction,
    /// Merchandise trade, maritime chokepoints, and supply-chain pressure.
    Trade,
    /// Commodity spot benchmarks and positioning reports.
    Commodities,
    /// Official public sanctions lists.
    Sanctions,
    /// Sovereign fiscal, inflation, FX, and macro indicators.
    Macro,
}

impl MarketCategory {
    /// All supported [`MarketCategory`] variants in canonical order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::CentralBanks,
            Self::Equities,
            Self::Filings,
            Self::Crypto,
            Self::Defi,
            Self::Prediction,
            Self::Trade,
            Self::Commodities,
            Self::Sanctions,
            Self::Macro,
        ]
    }

    /// Canonical kebab-case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CentralBanks => "central-banks",
            Self::Equities => "equities",
            Self::Filings => "filings",
            Self::Crypto => "crypto",
            Self::Defi => "defi",
            Self::Prediction => "prediction",
            Self::Trade => "trade",
            Self::Commodities => "commodities",
            Self::Sanctions => "sanctions",
            Self::Macro => "macro",
        }
    }

    /// Parses a category slug or common alias.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let norm = input.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match norm.as_str() {
            "central-banks" | "central-bank" | "cb" | "fx" | "rates" => Some(Self::CentralBanks),
            "equities" | "equity" | "stocks" => Some(Self::Equities),
            "filings" | "filing" | "edgar" | "lei" => Some(Self::Filings),
            "crypto" | "cex" | "dex" => Some(Self::Crypto),
            "defi" | "tvl" | "stablecoins" => Some(Self::Defi),
            "prediction" | "predictions" | "polymarket" | "kalshi" => Some(Self::Prediction),
            "trade" | "maritime" | "supply-chain" | "chokepoints" => Some(Self::Trade),
            "commodities" | "commodity" => Some(Self::Commodities),
            "sanctions" | "ofac" | "sdn" => Some(Self::Sanctions),
            "macro" | "macroeconomics" | "fiscal" => Some(Self::Macro),
            _ => None,
        }
    }
}

impl fmt::Display for MarketCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for MarketCategory {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            format!(
                "unknown market category '{s}'; expected one of: central-banks, equities, filings, crypto, defi, prediction, trade, commodities, sanctions, macro"
            )
        })
    }
}

/// Static descriptor for a curated zero-key public market data source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct MarketSourceSpec {
    /// Stable unique kebab-case source identifier.
    pub id: &'static str,
    /// Human-readable source name.
    pub name: &'static str,
    /// ISO 3166-1 alpha-2 country/jurisdiction code, or `"GLOBAL"`.
    pub country: &'static str,
    /// Geographic region grouping.
    pub region: MarketRegion,
    /// Primary market data category.
    pub category: MarketCategory,
    /// Canonical public HTTPS endpoint URL.
    pub endpoint_url: &'static str,
    /// Optional required `Accept` request header value.
    pub accept_header: Option<&'static str>,
    /// Optional non-UTF-8 response encoding hint (e.g. `"windows-1251"`).
    pub encoding_hint: Option<&'static str>,
    /// Operational rate-limit, header, or payload quirk caveat.
    pub rate_note: &'static str,
    /// Whether the endpoint requires zero mandatory API keys.
    pub zero_key: bool,
}

/// Query parameters for routing global market sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarketsQuery {
    /// Free-text query matched against source id, name, country, region, category, URL, and notes.
    pub query: String,
    /// Optional ISO country/jurisdiction code filter (e.g. `"US"`, `"MY"`, `"GLOBAL"`).
    pub country: Option<String>,
    /// Optional category filter.
    pub category: Option<MarketCategory>,
    /// Maximum number of sources to return (`0` short-circuits with empty sources).
    pub limit: usize,
    /// When `true`, marks execution as offline/stub routing only.
    pub offline: bool,
}

impl Default for MarketsQuery {
    fn default() -> Self {
        Self {
            query: String::new(),
            country: None,
            category: None,
            limit: DEFAULT_MARKETS_LIMIT,
            offline: false,
        }
    }
}

impl MarketsQuery {
    /// Creates a new [`MarketsQuery`] with default limit and online flag.
    #[must_use]
    pub fn new(query: impl Into<String>) -> Self {
        Self {
            query: query.into(),
            ..Self::default()
        }
    }
}

/// Routed market sources report carrying [`MARKETS_DISCLAIMER`] and caveats.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct MarketsReport {
    /// Echoed trimmed query text.
    pub query: String,
    /// Normalized country filter, if provided.
    pub country: Option<String>,
    /// Category filter, if provided.
    pub category: Option<MarketCategory>,
    /// Matching curated zero-key market source specs.
    pub sources: Vec<MarketSourceSpec>,
    /// Mandatory informational disclaimer.
    pub disclaimer: String,
    /// Whether this report was produced in offline/stub mode.
    pub offline: bool,
    /// Operational warnings (encoding, headers, soft-429, rate limits, offline status).
    pub warnings: Vec<String>,
}

/// Embedded registry of zero-key public market, central bank, crypto, DeFi,
/// prediction, trade, commodities, sanctions, and macro endpoints across 70
/// country/jurisdiction codes and all 6 regions.
pub const MARKET_SOURCES: &[MarketSourceSpec] = &[
    // -------------------------------------------------------------------------
    // Global: reference identifiers, central banks, trade, commodities, sanctions
    // -------------------------------------------------------------------------
    MarketSourceSpec {
        id: "openfigi-mapping",
        name: "OpenFIGI Mapping API v3",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Equities,
        endpoint_url: "https://api.openfigi.com/v3/mapping",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key unauthenticated tier allows 25 req/min and 10 jobs per request.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "gleif-lei-records",
        name: "GLEIF LEI Records API",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Filings,
        endpoint_url: "https://api.gleif.org/api/v1/lei-records",
        accept_header: Some("application/vnd.api+json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public zero-key JSON:API; keep concurrency polite (~60 req/min).",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bis-sdmx",
        name: "BIS SDMX Central Bank Statistics",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://stats.bis.org/api/v2/data",
        accept_header: Some("application/vnd.sdmx.data+json;version=2.0.0"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key SDMX v2 REST API; filter by dataflow and key to avoid large payloads.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "imf-portwatch-chokepoints",
        name: "IMF PortWatch Chokepoints (ArcGIS)",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Trade,
        endpoint_url: "https://services9.arcgis.com/weJ1QsnbMYJlCHdG/arcgis/rest/services/Daily_Chokepoints_Data/FeatureServer/0/query",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "ArcGIS may return HTTP 200 containing a soft-429/rate-limit error JSON body; always check with detect_portwatch_soft_429().",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "un-comtrade-preview",
        name: "UN Comtrade Public Preview API",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Trade,
        endpoint_url: "https://comtradeapi.un.org/public/v1/preview/C/A/HS",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public preview endpoint requires no key; capped at 500 records per call.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "world-bank-pink-sheet",
        name: "World Bank Commodity Markets (Pink Sheet)",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Commodities,
        endpoint_url: "https://www.worldbank.org/en/research/commodity-markets",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Monthly public Excel/data release page; fetch politely and cache monthly.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "world-bank-indicators",
        name: "World Bank Macro Indicators API v2",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Macro,
        endpoint_url: "https://api.worldbank.org/v2/country/all/indicator/FP.CPI.TOTL.ZG?format=json",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public JSON API; paginate with per_page/page.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "frankfurter-fx",
        name: "Frankfurter FX Reference Rates (v2)",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Macro,
        endpoint_url: "https://api.frankfurter.dev/v2/rates",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key FX API v2 (219 currencies + 39 assets, 137 central banks, history to 1948); cache responses for at least 1 hour.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "un-sc-sanctions",
        name: "UN Security Council Consolidated Sanctions List",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Sanctions,
        endpoint_url: "https://scsanctions.un.org/resources/xml/en/consolidated.xml",
        accept_header: Some("application/xml"),
        encoding_hint: Some("utf-8"),
        rate_note: "Large static XML snapshot; stream/cache daily and do not poll per request.",
        zero_key: true,
    },
    // -------------------------------------------------------------------------
    // Global: Crypto exchanges, derivatives, DeFi, prediction markets
    // -------------------------------------------------------------------------
    MarketSourceSpec {
        id: "binance-ticker",
        name: "Binance Public Spot Ticker",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Crypto,
        endpoint_url: "https://api.binance.com/api/v3/ticker/24hr",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public endpoint; respect weight limits (X-MBX-USED-WEIGHT) and regional access blocks.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "coinbase-exchange-products",
        name: "Coinbase Exchange Public Products",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Crypto,
        endpoint_url: "https://api.exchange.coinbase.com/products",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public REST limit ~10 req/s per IP; send a descriptive User-Agent header.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "kraken-ticker",
        name: "Kraken Public Ticker",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Crypto,
        endpoint_url: "https://api.kraken.com/0/public/Ticker",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public zero-key ticker; keep polling ~1 req/s.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "okx-ticker",
        name: "OKX Public Spot Tickers",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Crypto,
        endpoint_url: "https://www.okx.com/api/v5/market/tickers?instType=SPOT",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public v5 endpoint; ~20 req/2s per IP.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bybit-ticker",
        name: "Bybit Public Spot Tickers",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Crypto,
        endpoint_url: "https://api.bybit.com/v5/market/tickers?category=spot",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public v5 endpoint; respect HTTP 403/10006 rate-limit backoff.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "hyperliquid-info",
        name: "Hyperliquid Public Info API",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Crypto,
        endpoint_url: "https://api.hyperliquid.xyz/info",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key POST JSON info endpoint (e.g. metaAndAssetCtxs); weight-limited per IP.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "deribit-public",
        name: "Deribit Public Book Summary",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Crypto,
        endpoint_url: "https://www.deribit.com/api/v2/public/get_book_summary_by_currency?currency=BTC&kind=option",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public v2 options/futures summary; keep requests under credit budget.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "defillama-protocols",
        name: "DefiLlama Protocols TVL API",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Defi,
        endpoint_url: "https://api.llama.fi/protocols",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public JSON; response is several MB so cache locally.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "defillama-protocol",
        name: "DefiLlama Single Protocol TVL API",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Defi,
        endpoint_url: "https://api.llama.fi/protocol/aave",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key per-protocol history JSON; parse with parse_defillama_protocol_tvl().",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "defillama-stablecoins",
        name: "DefiLlama Stablecoins API",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Defi,
        endpoint_url: "https://stablecoins.llama.fi/stablecoins",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public JSON; cache hourly.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "defillama-yields",
        name: "DefiLlama Yields Pools API",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Defi,
        endpoint_url: "https://yields.llama.fi/pools",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public JSON pool APYs; large payload so cache aggressively.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "ethbeat-l2",
        name: "ETHBeat Layer-2 Analytics API",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Defi,
        endpoint_url: "https://api.ethbeat.org/v1/",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key L2 scaling replacement for retired L2BEAT /api/scaling/summary (410).",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "polymarket-gamma",
        name: "Polymarket Gamma Markets API",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Prediction,
        endpoint_url: "https://gamma-api.polymarket.com/markets",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public read-only market metadata; paginate with limit/offset.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "polymarket-clob",
        name: "Polymarket CLOB Markets API",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Prediction,
        endpoint_url: "https://clob.polymarket.com/markets",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public read-only orderbook/markets endpoint; no auth required for reads.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "kalshi-public-markets",
        name: "Kalshi Public Trade API Markets",
        country: "GLOBAL",
        region: MarketRegion::Global,
        category: MarketCategory::Prediction,
        endpoint_url: "https://api.elections.kalshi.com/trade-api/v2/markets",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public read-only market listing; cursor-paginated, respect polite rate limits.",
        zero_key: true,
    },
    // -------------------------------------------------------------------------
    // Americas (11 countries)
    // -------------------------------------------------------------------------
    MarketSourceSpec {
        id: "sec-edgar-submissions",
        name: "SEC EDGAR Submissions API",
        country: "US",
        region: MarketRegion::Americas,
        category: MarketCategory::Filings,
        endpoint_url: "https://data.sec.gov/submissions/",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Requires descriptive User-Agent header (app + contact email) and strict <= 10 req/s cap.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "sec-edgar-tickers",
        name: "SEC EDGAR Company Tickers JSON",
        country: "US",
        region: MarketRegion::Americas,
        category: MarketCategory::Filings,
        endpoint_url: "https://www.sec.gov/files/company_tickers.json",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Requires descriptive User-Agent header and <= 10 req/s; cache daily.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "nasdaq-listed-dir",
        name: "Nasdaq Trader Listed Symbols Directory",
        country: "US",
        region: MarketRegion::Americas,
        category: MarketCategory::Equities,
        endpoint_url: "https://www.nasdaqtrader.com/dynamic/symdir/nasdaqlisted.txt",
        accept_header: Some("text/plain"),
        encoding_hint: Some("utf-8"),
        rate_note: "Pipe-delimited daily symbol file; cache once per trading day.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "nyfed-reference-rates",
        name: "NY Fed Markets Reference Rates",
        country: "US",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://markets.newyorkfed.org/api/rates/all/latest.json",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public zero-key SOFR/EFFR/OBFR JSON feed.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "nyfed-gscpi",
        name: "NY Fed Global Supply Chain Pressure Index",
        country: "US",
        region: MarketRegion::Americas,
        category: MarketCategory::Trade,
        endpoint_url: "https://www.newyorkfed.org/research/policy/gscpi",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Monthly public GSCPI release page linking downloadable dataset.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "us-treasury-fiscal-data",
        name: "US Treasury Fiscal Data (Debt to the Penny)",
        country: "US",
        region: MarketRegion::Americas,
        category: MarketCategory::Macro,
        endpoint_url: "https://api.fiscaldata.treasury.gov/services/api/fiscal_service/v2/accounting/od/debt_to_penny",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public zero-key REST API; paginate with page[size] and page[number].",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "fred-public-csv",
        name: "FRED Public Series CSV",
        country: "US",
        region: MarketRegion::Americas,
        category: MarketCategory::Macro,
        endpoint_url: "https://fred.stlouisfed.org/graph/fredgraph.csv?id=DFF",
        accept_header: Some("text/csv"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key direct CSV download (API key only needed for api.stlouisfed.org JSON).",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cftc-cot-legacy",
        name: "CFTC Commitments of Traders (Legacy Futures)",
        country: "US",
        region: MarketRegion::Americas,
        category: MarketCategory::Commodities,
        endpoint_url: "https://www.cftc.gov/dea/newcot/deacom.txt",
        accept_header: Some("text/plain"),
        encoding_hint: Some("utf-8"),
        rate_note: "Weekly CSV/text release published Fridays; cache weekly.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "ofac-sdn-xml",
        name: "US Treasury OFAC SDN Sanctions List XML",
        country: "US",
        region: MarketRegion::Americas,
        category: MarketCategory::Sanctions,
        endpoint_url: "https://sanctionslistservice.ofac.treas.gov/api/PublicationPreview/exports/SDN.XML",
        accept_header: Some("application/xml"),
        encoding_hint: Some("utf-8"),
        rate_note: "Large XML file; stream/cache daily and do not treat as legal compliance determination.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "boc-valet-fx",
        name: "Bank of Canada Valet API (Daily FX)",
        country: "CA",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bankofcanada.ca/valet/observations/group/FX_RATES_DAILY/json",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public zero-key Valet JSON API; polite daily caching recommended.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "banxico-fix-rss",
        name: "Banco de México (Banxico) FIX RSS Feed",
        country: "MX",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.banxico.org.mx/rsscb/rss?BMXC_canal=fix&BMXC_idioma=es",
        accept_header: Some("application/rss+xml"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key RSS feed; Banxico SIE JSON REST requires a free token separately.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bcb-sgs",
        name: "Banco Central do Brasil SGS API",
        country: "BR",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://api.bcb.gov.br/dados/serie/bcdata.sgs.432/dados/ultimos/10?formato=json",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public SGS time series (example: Selic target 432).",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bcentral-cl",
        name: "Banco Central de Chile Statistics",
        country: "CL",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bcentral.cl/web/banco-central/estadisticas",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public statistics portal; programmatic API requires registration.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "banrep-co",
        name: "Banco de la República Colombia Statistics",
        country: "CO",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.banrep.gov.co/es/estadisticas",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public portal for TRM, policy rate, and macro series.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bcrp-data-api",
        name: "Banco Central de Reserva del Perú Data API",
        country: "PE",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://estadisticas.bcrp.gob.pe/estadisticas/series/api/PD04637PD/json",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key JSON series API served with Content-Type: text/html; parse body as JSON and keep request volume modest.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bcra-monetarias",
        name: "BCRA Monetary Statistics API v4",
        country: "AR",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://api.bcra.gob.ar/estadisticas/v4.0/Monetarias",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public JSON API v4.0 from Banco Central de la República Argentina (v3.0 retired HTTP 410).",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bcu-uy-fx",
        name: "Banco Central del Uruguay Exchange Rates",
        country: "UY",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bcu.gub.uy/Estadisticas-e-Indicadores/Paginas/Cotizaciones.aspx",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public daily FX quotations page; cache daily.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bcp-py-fx",
        name: "Banco Central del Paraguay FX Rates",
        country: "PY",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bcp.gov.py/webapps/web/cotizacion/monedas",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public daily currency reference page.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bce-ec-macro",
        name: "Banco Central del Ecuador Economic Info",
        country: "EC",
        region: MarketRegion::Americas,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bce.fin.ec/index.php/informacioneconomica",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public economic statistics portal.",
        zero_key: true,
    },
    // -------------------------------------------------------------------------
    // Europe (25 countries / jurisdictions)
    // -------------------------------------------------------------------------
    MarketSourceSpec {
        id: "ecb-data-portal-sdmx",
        name: "ECB Data Portal SDMX API",
        country: "EU",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://data-api.ecb.europa.eu/service/data/EXR/D.USD.EUR.SP00.A?format=jsondata",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key SDMX REST API; query narrow series ranges.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "eurostat-comext",
        name: "Eurostat Comext External Trade API",
        country: "EU",
        region: MarketRegion::Europe,
        category: MarketCategory::Trade,
        endpoint_url: "https://ec.europa.eu/eurostat/api/comext/dissemination/statistics/1.0/data/ds-045409",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key JSON-stat API; specify reporter/partner/product filters to avoid async large-job queues.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "boe-iadb",
        name: "Bank of England IADB Database",
        country: "GB",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bankofengland.co.uk/boeapps/database/fromshowcolumns.asp",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public CSV/XML query interface; avoid rapid automated bursts.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "uk-fcdo-sanctions",
        name: "UK FCDO Sanctions List XML",
        country: "GB",
        region: MarketRegion::Europe,
        category: MarketCategory::Sanctions,
        endpoint_url: "https://sanctionslist.fcdo.gov.uk/docs/UK-Sanctions-List.xml",
        accept_header: Some("application/xml"),
        encoding_hint: Some("utf-8"),
        rate_note: "Large static XML snapshot (replaces retired OFSI 409); stream/cache daily.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "uk-ons-datasets",
        name: "UK ONS Open Datasets API",
        country: "GB",
        region: MarketRegion::Europe,
        category: MarketCategory::Macro,
        endpoint_url: "https://api.ons.gov.uk/v1/datasets",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public macro catalog API; ~120 req/10s cap.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "snb-data-portal",
        name: "Swiss National Bank Data Portal",
        country: "CH",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://data.snb.ch/en/topics/ziredev/cube/zimoma",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public SNB cube portal offering CSV/XLSX/API exports.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "norges-bank-sdmx",
        name: "Norges Bank SDMX Exchange Rate API",
        country: "NO",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://data.norges-bank.no/api/data/EXR/B.USD.NOK.SP?format=sdmx-json",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key SDMX-JSON API; polite caching recommended.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "riksbank-swea",
        name: "Sveriges Riksbank SWEA API v1",
        country: "SE",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://api.riksbank.se/swea/v1/Observations/Latest/ByGroup/130",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public REST API; ~5 req/s recommended.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "nationalbanken-dk-fx",
        name: "Danmarks Nationalbank Currency Rates XML",
        country: "DK",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.nationalbanken.dk/api/currencyratesxml",
        accept_header: Some("application/xml"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public daily FX fixing XML; cache daily.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "nbp-pl-fx",
        name: "Narodowy Bank Polski FX Table A API",
        country: "PL",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://api.nbp.pl/api/exchangerates/tables/A/?format=json",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public JSON/XML API; max 93-day range per single request.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cnb-cz-fx",
        name: "Czech National Bank Daily FX Fixing",
        country: "CZ",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.cnb.cz/en/financial-markets/foreign-exchange-market/central-bank-exchange-rate-fixing/central-bank-exchange-rate-fixing/daily.txt",
        accept_header: Some("text/plain"),
        encoding_hint: Some("utf-8"),
        rate_note: "Pipe-delimited daily fixing text; cache daily.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "mnb-hu-fx",
        name: "Magyar Nemzeti Bank Exchange Rates",
        country: "HU",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.mnb.hu/en/arfolyamok",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public FX page (SOAP service also available without key).",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bnr-ro-fx",
        name: "National Bank of Romania FX XML",
        country: "RO",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bnr.ro/nbrfxrates.xml",
        accept_header: Some("application/xml"),
        encoding_hint: Some("utf-8"),
        rate_note: "Static daily XML feed; cache daily.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bundesbank-sdmx",
        name: "Deutsche Bundesbank SDMX API",
        country: "DE",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://api.statistiken.bundesbank.de/rest/data/BBEX3/D.USD.EUR.BB.AC.000",
        accept_header: Some("application/vnd.sdmx.data+json;version=1.0.0"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key SDMX REST endpoint; specify startPeriod/endPeriod.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "banque-de-france-webstat",
        name: "Banque de France Webstat",
        country: "FR",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://webstat.banque-france.fr/en/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public portal; API portal offers registered tiers.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "banca-ditalia-fx",
        name: "Banca d'Italia Reference Exchange Rates",
        country: "IT",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bancaditalia.it/compiti/operazioni-cambi/cambio/index.html",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public reference FX rates portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bde-es-stats",
        name: "Banco de España Statistics",
        country: "ES",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bde.es/webbe/en/estadisticas/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public statistical bulletin and CSV exports.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "dnb-nl-stats",
        name: "De Nederlandsche Bank Statistics",
        country: "NL",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.dnb.nl/en/statistics/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public Dutch central bank statistics portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "nbb-be-stat",
        name: "National Bank of Belgium Online Statistics",
        country: "BE",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://stat.nbb.be/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public NBB.Stat portal with SDMX/CSV exports.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "oenb-at-stats",
        name: "Oesterreichische Nationalbank Statistics",
        country: "AT",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.oenb.at/en/Statistics.html",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public Austrian central bank statistics portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bof-fi-stats",
        name: "Bank of Finland Open Data",
        country: "FI",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.suomenpankki.fi/en/Statistics/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public open-data portal for Finnish rates and macro series.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbi-ie-stats",
        name: "Central Bank of Ireland Statistics",
        country: "IE",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.centralbank.ie/statistics",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public statistical tables and downloadable CSVs.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bportugal-bpstat",
        name: "Banco de Portugal BPstat Data API v1",
        country: "PT",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://bpstat.bportugal.pt/data/v1/",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Public BPstat JSON-stat API; query bounded series.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbr-ru-fx-xml",
        name: "Bank of Russia (CBR) Daily Exchange Rates XML",
        country: "RU",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.cbr.ru/scripts/XML_daily.asp",
        accept_header: Some("application/xml"),
        encoding_hint: Some("windows-1251"),
        rate_note: "Returns windows-1251 XML with comma decimal separators; decode before UTF-8 parsing.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbrt-tr-fx-xml",
        name: "CBRT (TCMB) Daily Exchange Rates XML",
        country: "TR",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.tcmb.gov.tr/kurlar/today.xml",
        accept_header: Some("application/xml"),
        encoding_hint: Some("utf-8"),
        rate_note: "Updated once per business day at 15:30 TRT; cache daily.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "nbu-ua-fx",
        name: "National Bank of Ukraine Exchange API",
        country: "UA",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://bank.gov.ua/NBUStatService/v1/statdirectory/exchange?json",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public JSON API; cache daily.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cb-is-stats",
        name: "Central Bank of Iceland Statistics",
        country: "IS",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.cb.is/statistics/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public ISK FX and policy-rate statistics portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bog-gr-stats",
        name: "Bank of Greece Statistics",
        country: "GR",
        region: MarketRegion::Europe,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bankofgreece.gr/en/statistics",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public statistical tables portal.",
        zero_key: true,
    },
    // -------------------------------------------------------------------------
    // Asia-Pacific (17 countries / jurisdictions)
    // -------------------------------------------------------------------------
    MarketSourceSpec {
        id: "bnm-exchange-rate",
        name: "Bank Negara Malaysia Open API (FX)",
        country: "MY",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://api.bnm.gov.my/public/exchange-rate",
        accept_header: Some("application/vnd.BNM.API.v1+json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Requires Accept: application/vnd.BNM.API.v1+json header; zero API key.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "boj-stat-search",
        name: "Bank of Japan Time-Series Data Search",
        country: "JP",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.stat-search.boj.or.jp/index_en.html",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public portal offering CSV downloads of BOJ series.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "jpx-equities-stats",
        name: "JPX Listed Equities Statistics",
        country: "JP",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::Equities,
        endpoint_url: "https://www.jpx.co.jp/english/markets/statistics-equities/misc/01.html",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public monthly market statistics and Excel sheets.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "pbc-cn-portal",
        name: "People's Bank of China Portal",
        country: "CN",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.pbc.gov.cn/en/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public English portal for monetary policy and reserve announcements.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "hkma-open-api",
        name: "HKMA Open API (Daily Effective Exchange Rate)",
        country: "HK",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://api.hkma.gov.hk/public/market-data-and-statistics/monthly-statistical-bulletin/er-ir/er-eeri-daily",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public JSON API; paginate with pagesize/offset.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "mas-exchange-rates",
        name: "MAS Singapore Exchange Rates API",
        country: "SG",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://eservices.mas.gov.sg/api/action/datastore/search.json",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key CKAN datastore API; pass resource_id for the desired FX/rate table.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bok-kr-portal",
        name: "Bank of Korea Public Portal",
        country: "KR",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bok.or.kr/eng/main/main.do",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public portal; ECOS REST API requires a free registered key separately.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbc-tw-portal",
        name: "Central Bank of the Republic of China (Taiwan)",
        country: "TW",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.cbc.gov.tw/en/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public English statistics and FX releases.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "rbi-in-dbie",
        name: "Reserve Bank of India DBIE Portal",
        country: "IN",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://data.rbi.org.in/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public Database on Indian Economy portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bi-id-fx",
        name: "Bank Indonesia Transaction FX Rates",
        country: "ID",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bi.go.id/en/statistik/informasi-kurs/transaksi-bi/default.aspx",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public daily JISDOR/transaction FX reference page.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bot-th-stats",
        name: "Bank of Thailand Statistics",
        country: "TH",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bot.or.th/en/statistics.html",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public stats portal; developer API requires separate registration.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bsp-ph-stats",
        name: "Bangko Sentral ng Pilipinas Statistics",
        country: "PH",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bsp.gov.ph/SitePages/Statistics/Statistics.aspx",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public Philippine monetary and FX tables.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "sbv-vn-portal",
        name: "State Bank of Vietnam Portal",
        country: "VN",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.sbv.gov.vn/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public central reference FX and policy announcements.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "rbnz-nz-stats",
        name: "Reserve Bank of New Zealand Statistics",
        country: "NZ",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.rbnz.govt.nz/statistics",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public statistical spreadsheets for OCR, FX, and inflation.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "sbp-pk-ecodata",
        name: "State Bank of Pakistan Economic Data",
        country: "PK",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.sbp.org.pk/ecodata/index2.asp",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public economic data index and FX bulletins.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bb-bd-econdata",
        name: "Bangladesh Bank Economic Data",
        country: "BD",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bb.org.bd/en/index.php/econdata/index",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public monetary and FX statistics page.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbsl-lk-stats",
        name: "Central Bank of Sri Lanka Statistics",
        country: "LK",
        region: MarketRegion::AsiaPacific,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.cbsl.gov.lk/en/statistics",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public daily FX and economic indicators page.",
        zero_key: true,
    },
    // -------------------------------------------------------------------------
    // Middle East (8 countries)
    // -------------------------------------------------------------------------
    MarketSourceSpec {
        id: "cbuae-ae-stats",
        name: "Central Bank of the UAE Statistics",
        country: "AE",
        region: MarketRegion::MiddleEast,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.centralbank.ae/en/statistics/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public FX, EIBOR, and monetary statistics portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "sama-sa-reports",
        name: "Saudi Central Bank (SAMA) Economic Reports",
        country: "SA",
        region: MarketRegion::MiddleEast,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.sama.gov.sa/en-US/EconomicReports/Pages/default.aspx",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public monthly statistical bulletins and policy-rate releases.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "qcb-qa-stats",
        name: "Qatar Central Bank Statistics",
        country: "QA",
        region: MarketRegion::MiddleEast,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.qcb.gov.qa/en/Pages/Statistics.aspx",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public QCB statistical tables portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "boi-il-sdmx",
        name: "Bank of Israel SDMX Exchange Rate API",
        country: "IL",
        region: MarketRegion::MiddleEast,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://edge.boi.gov.il/FusionEdgeServer/sdmx/v2/data/dataflow/BOI.STATISTICS/EXR/1.0/RER_USD_ILS",
        accept_header: Some("application/xml"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key SDMX v2 endpoint; cache daily.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbk-kw-stats",
        name: "Central Bank of Kuwait Statistics",
        country: "KW",
        region: MarketRegion::MiddleEast,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.cbk.gov.kw/en/statistics-and-publication",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public Kuwaiti Dinar FX and discount-rate releases.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbb-bh-stats",
        name: "Central Bank of Bahrain Statistics",
        country: "BH",
        region: MarketRegion::MiddleEast,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.cbb.gov.bh/statistics/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public statistical bulletins portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbo-om-stats",
        name: "Central Bank of Oman Statistics",
        country: "OM",
        region: MarketRegion::MiddleEast,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://cbo.gov.om/Pages/Statistics.aspx",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public Oman monetary and FX portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbj-jo-stats",
        name: "Central Bank of Jordan Statistics",
        country: "JO",
        region: MarketRegion::MiddleEast,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.cbj.gov.jo/en/Pages/Statistics.aspx",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public statistical tables portal.",
        zero_key: true,
    },
    // -------------------------------------------------------------------------
    // Africa (9 countries)
    // -------------------------------------------------------------------------
    MarketSourceSpec {
        id: "sarb-za-webapi",
        name: "South African Reserve Bank Web API",
        country: "ZA",
        region: MarketRegion::Africa,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://custom.resbank.co.za/SarbWebApi/WebIndicators/Shared/GetTimeseriesObservations",
        accept_header: Some("application/json"),
        encoding_hint: Some("utf-8"),
        rate_note: "Zero-key public SARB JSON observations endpoint; query specific series codes.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbn-ng-fx",
        name: "Central Bank of Nigeria Exchange Rates",
        country: "NG",
        region: MarketRegion::Africa,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.cbn.gov.ng/rates/ExchRateByCurrency.asp",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public official FX table page; cache daily.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbk-ke-fx",
        name: "Central Bank of Kenya Forex Rates",
        country: "KE",
        region: MarketRegion::Africa,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.centralbank.go.ke/rates/forex-exchange-rates/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public indicative FX rates page.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "cbe-eg-stats",
        name: "Central Bank of Egypt Statistics",
        country: "EG",
        region: MarketRegion::Africa,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.cbe.org.eg/en/economic-research/statistics",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public FX, inflation, and policy-rate portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bkam-ma-fx",
        name: "Bank Al-Maghrib FX Indicators",
        country: "MA",
        region: MarketRegion::Africa,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bkam.ma/en/Markets/Key-indicators/Foreign-exchange-market",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public MAD reference FX portal.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bog-gh-fx",
        name: "Bank of Ghana Exchange Rates",
        country: "GH",
        region: MarketRegion::Africa,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bog.gov.gh/economic-data/exchange-rate/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public GHS daily interbank FX page.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bot-tz-fx",
        name: "Bank of Tanzania Exchange Rates",
        country: "TZ",
        region: MarketRegion::Africa,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bot.go.tz/ExchangeRate/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public TZS daily exchange rate page.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "nbe-et-fx",
        name: "National Bank of Ethiopia Exchange Rates",
        country: "ET",
        region: MarketRegion::Africa,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://nbe.gov.et/exchange-rate/",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public ETB daily FX page.",
        zero_key: true,
    },
    MarketSourceSpec {
        id: "bom-mu-fx",
        name: "Bank of Mauritius Indicative FX Rates",
        country: "MU",
        region: MarketRegion::Africa,
        category: MarketCategory::CentralBanks,
        endpoint_url: "https://www.bom.mu/markets/foreign-exchange/indicative-exchange-rates",
        accept_header: None,
        encoding_hint: Some("utf-8"),
        rate_note: "Public MUR indicative FX rates page.",
        zero_key: true,
    },
];

/// Normalizes a user-supplied country/jurisdiction filter code.
fn normalize_country(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let upper = trimmed.to_ascii_uppercase();
    let canonical = match upper.as_str() {
        "UK" | "GBR" => "GB",
        "USA" => "US",
        "UAE" => "AE",
        "INT" | "INTL" | "WORLD" => "GLOBAL",
        other => other,
    };
    Some(canonical.to_owned())
}

/// Checks whether a source spec matches all whitespace-delimited query tokens.
fn matches_query(spec: &MarketSourceSpec, query_lower: &str) -> bool {
    if query_lower.is_empty() {
        return true;
    }
    let haystack = format!(
        "{} {} {} {} {} {} {} {}",
        spec.id,
        spec.name,
        spec.country,
        spec.region.as_str(),
        spec.category.as_str(),
        spec.endpoint_url,
        spec.accept_header.unwrap_or(""),
        spec.rate_note,
    )
    .to_ascii_lowercase();
    let haystack_spaced = haystack.replace(['-', '_'], " ");
    query_lower.split_whitespace().all(|token| {
        let token_spaced = token.replace(['-', '_'], " ");
        haystack.contains(token) || haystack_spaced.contains(&token_spaced)
    })
}

/// Routes a [`MarketsQuery`] against [`MARKET_SOURCES`], respecting `country`,
/// `category`, `query`, and `limit`. When `limit == 0`, short-circuits and
/// returns an empty `sources` list alongside [`MARKETS_DISCLAIMER`].
#[must_use]
pub fn route_markets(query: &MarketsQuery) -> MarketsReport {
    let trimmed_query = query.query.trim().to_owned();
    let country = query.country.as_deref().and_then(normalize_country);

    if query.limit == 0 {
        return MarketsReport {
            query: trimmed_query,
            country,
            category: query.category,
            sources: Vec::new(),
            disclaimer: MARKETS_DISCLAIMER.to_owned(),
            offline: query.offline,
            warnings: Vec::new(),
        };
    }

    let query_lower = trimmed_query.to_ascii_lowercase();
    let mut sources: Vec<MarketSourceSpec> = MARKET_SOURCES
        .iter()
        .copied()
        .filter(|spec| {
            if let Some(ref c) = country
                && !spec.country.eq_ignore_ascii_case(c)
            {
                return false;
            }
            if let Some(cat) = query.category
                && spec.category != cat
            {
                return false;
            }
            matches_query(spec, &query_lower)
        })
        .take(query.limit)
        .collect();

    let mut warnings = Vec::new();
    if sources.iter().any(|s| s.id == "imf-portwatch-chokepoints") {
        warnings.push(
            "IMF PortWatch ArcGIS can return HTTP 200 with embedded 429/rate-limit JSON; verify payloads with detect_portwatch_soft_429()."
                .to_owned(),
        );
    }
    if sources
        .iter()
        .any(|s| s.encoding_hint == Some("windows-1251"))
    {
        warnings.push(
            "CBR XML endpoint serves windows-1251 bytes; decode to UTF-8 before XML parsing."
                .to_owned(),
        );
    }
    if sources.iter().any(|s| s.id == "bnm-exchange-rate") {
        warnings.push(
            "BNM Open API requires header Accept: application/vnd.BNM.API.v1+json.".to_owned(),
        );
    }
    if sources.iter().any(|s| s.id == "bcrp-data-api") {
        warnings.push(
            "BCRP Data API may serve JSON with Content-Type: text/html; parse the body directly as JSON."
                .to_owned(),
        );
    }
    if sources
        .iter()
        .any(|s| s.id == "sec-edgar-submissions" || s.id == "sec-edgar-tickers")
    {
        warnings.push(
            "SEC EDGAR requires a descriptive User-Agent header and enforces <= 10 req/s."
                .to_owned(),
        );
    }
    if sources.is_empty() {
        if trimmed_query.is_empty() {
            warnings
                .push("No curated zero-key market sources matched the given filters.".to_owned());
        } else {
            warnings.push(format!(
                "No curated zero-key market sources matched '{trimmed_query}'. The query argument filters the curated source registry (not a live ticker quote lookup); try omitting the query or filtering with --category equities / --country US."
            ));
        }
    }

    // Preserve deterministic ordering as curated in MARKET_SOURCES.
    sources.shrink_to_fit();

    MarketsReport {
        query: trimmed_query,
        country,
        category: query.category,
        sources,
        disclaimer: MARKETS_DISCLAIMER.to_owned(),
        offline: query.offline,
        warnings,
    }
}

/// Returns the sorted unique ISO country/jurisdiction codes represented in
/// [`MARKET_SOURCES`] (excluding the catch-all `"GLOBAL"` bucket).
#[must_use]
pub fn supported_market_countries() -> Vec<&'static str> {
    let unique: BTreeSet<&'static str> = MARKET_SOURCES
        .iter()
        .map(|s| s.country)
        .filter(|c| *c != "GLOBAL")
        .collect();
    unique.into_iter().collect()
}

/// Returns `true` when an IMF PortWatch ArcGIS HTTP 200 response body actually
/// carries a soft-429 / rate-limit / quota-exceeded error payload.
#[must_use]
pub fn detect_portwatch_soft_429(body: &str) -> bool {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return false;
    }

    if let Ok(json) = serde_json::from_str::<Value>(trimmed) {
        if let Some(error) = json.get("error") {
            let code_is_429 = match error.get("code") {
                Some(Value::Number(n)) => n.as_u64() == Some(429),
                Some(Value::String(s)) => s.trim() == "429",
                _ => false,
            };
            if code_is_429 {
                return true;
            }
            if contains_rate_limit_term(error.get("message").and_then(Value::as_str).unwrap_or(""))
            {
                return true;
            }
            if let Some(details) = error.get("details").and_then(Value::as_array)
                && details
                    .iter()
                    .filter_map(Value::as_str)
                    .any(contains_rate_limit_term)
            {
                return true;
            }
            if let Some(detail) = error.get("details").and_then(Value::as_str)
                && contains_rate_limit_term(detail)
            {
                return true;
            }
        }
        if let Some(msg) = json.get("message").and_then(Value::as_str)
            && contains_rate_limit_term(msg)
        {
            return true;
        }
        // Valid JSON without error/message rate-limit markers is not a soft 429
        // (avoids false positives on numeric data values containing "429").
        return false;
    }

    let lower = trimmed.to_ascii_lowercase();
    contains_rate_limit_term(&lower) || (lower.contains("error") && lower.contains("429"))
}

fn contains_rate_limit_term(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("too many requests")
        || lower.contains("rate limit")
        || lower.contains("rate-limit")
        || lower.contains("quota exceeded")
        || lower.contains("throttl")
        || lower.contains("http 429")
        || lower.contains("status 429")
}

/// Counts total filings in an SEC EDGAR submissions JSON document
/// (`filings.recent` array length plus any `filings.files[].filingCount`).
/// Returns `0` when the expected structure is absent.
#[must_use]
pub fn parse_sec_edgar_submissions_count(json: &Value) -> usize {
    let Some(filings) = json.get("filings") else {
        return 0;
    };

    let recent_count = filings
        .get("recent")
        .and_then(|recent| {
            recent
                .get("accessionNumber")
                .and_then(Value::as_array)
                .or_else(|| recent.get("form").and_then(Value::as_array))
                .or_else(|| recent.get("filingDate").and_then(Value::as_array))
                .map(Vec::len)
        })
        .unwrap_or(0);

    let archive_count = filings
        .get("files")
        .and_then(Value::as_array)
        .map(|files| {
            files
                .iter()
                .filter_map(|entry| entry.get("filingCount").and_then(Value::as_u64))
                .fold(0usize, |acc, n| {
                    acc.saturating_add(usize::try_from(n).unwrap_or(usize::MAX))
                })
        })
        .unwrap_or(0);

    recent_count.saturating_add(archive_count)
}

/// Parses a DefiLlama protocol payload into `(name, tvl_usd)`.
///
/// Supports:
/// - Summary shape (`/protocols`): `{"name": "...", "tvl": 12345.6}`
/// - Detailed shape (`/protocol/<slug>`): `{"name": "...", "tvl": [{"totalLiquidityUSD": 12345.6}]}`
/// - Fallback `currentChainTvls` object summing non-synthetic chain keys.
#[must_use]
pub fn parse_defillama_protocol_tvl(json: &Value) -> Option<(String, f64)> {
    let name = json
        .get("name")
        .and_then(Value::as_str)
        .or_else(|| json.get("slug").and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())?;

    let tvl = if let Some(direct) = json.get("tvl").and_then(Value::as_f64) {
        Some(direct)
    } else if let Some(series) = json.get("tvl").and_then(Value::as_array) {
        series
            .last()
            .and_then(|point| point.get("totalLiquidityUSD"))
            .and_then(Value::as_f64)
    } else if let Some(chains) = json.get("currentChainTvls").and_then(Value::as_object) {
        let mut sum = 0.0f64;
        let mut found = false;
        for (chain, val) in chains {
            if is_synthetic_chain_tvl_key(chain) {
                continue;
            }
            if let Some(num) = val.as_f64()
                && num.is_finite()
            {
                sum += num;
                found = true;
            }
        }
        found.then_some(sum)
    } else {
        None
    }?;

    if !tvl.is_finite() {
        return None;
    }

    Some((name.to_owned(), tvl))
}

fn is_synthetic_chain_tvl_key(key: &str) -> bool {
    let lower = key.to_ascii_lowercase();
    lower.contains('-')
        || matches!(
            lower.as_str(),
            "staking" | "borrowed" | "pool2" | "vesting" | "treasury" | "offers" | "dcandlsoverlap"
        )
}

/// Standard Windows-1251 mapping for bytes `0x80..=0xBF` (byte `0x98` is
/// undefined in Windows-1251 and maps to U+FFFD).
const WINDOWS_1251_80_BF: [char; 64] = [
    '\u{0402}', '\u{0403}', '\u{201A}', '\u{0453}', '\u{201E}', '\u{2026}', '\u{2020}', '\u{2021}',
    '\u{20AC}', '\u{2030}', '\u{0409}', '\u{2039}', '\u{040A}', '\u{040C}', '\u{040B}', '\u{040F}',
    '\u{0452}', '\u{2018}', '\u{2019}', '\u{201C}', '\u{201D}', '\u{2022}', '\u{2013}', '\u{2014}',
    '\u{FFFD}', '\u{2122}', '\u{0459}', '\u{203A}', '\u{045A}', '\u{045C}', '\u{045B}', '\u{045F}',
    '\u{00A0}', '\u{040E}', '\u{045E}', '\u{0408}', '\u{00A4}', '\u{0490}', '\u{00A6}', '\u{00A7}',
    '\u{0401}', '\u{00A9}', '\u{0404}', '\u{00AB}', '\u{00AC}', '\u{00AD}', '\u{00AE}', '\u{0407}',
    '\u{00B0}', '\u{00B1}', '\u{0406}', '\u{0456}', '\u{0491}', '\u{00B5}', '\u{00B6}', '\u{00B7}',
    '\u{0451}', '\u{2116}', '\u{0454}', '\u{00BB}', '\u{0458}', '\u{0405}', '\u{0455}', '\u{0457}',
];

/// Decodes raw Windows-1251 bytes (e.g. Bank of Russia `XML_daily.asp` payloads)
/// into UTF-8 without external dependencies or unsafe code.
#[must_use]
pub fn decode_windows_1251(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        let ch = if b < 0x80 {
            char::from(b)
        } else if b < 0xC0 {
            WINDOWS_1251_80_BF[usize::from(b - 0x80)]
        } else {
            char::from_u32(0x0410 + u32::from(b - 0xC0)).unwrap_or('\u{FFFD}')
        };
        out.push(ch);
    }
    out
}

/// Offline/stub executor returning curated source routing without issuing any
/// network requests. Always sets `offline = true` and preserves
/// [`MARKETS_DISCLAIMER`].
#[must_use]
pub fn execute_markets_offline_or_stub(query: &MarketsQuery) -> MarketsReport {
    let mut report = route_markets(query);
    report.offline = true;
    if query.limit > 0 {
        report.warnings.push(
            "Offline/stub mode: returning curated source routing only; no live HTTP requests were executed."
                .to_owned(),
        );
    }
    report
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use serde_json::json;

    use super::*;

    #[test]
    fn registry_covers_at_least_48_unique_countries() {
        let countries = supported_market_countries();
        assert!(
            countries.len() >= 48,
            "expected >= 48 countries, found {}: {:?}",
            countries.len(),
            countries
        );
        let dedup: HashSet<&str> = countries.iter().copied().collect();
        assert_eq!(dedup.len(), countries.len());
    }

    #[test]
    fn all_six_regions_and_all_categories_are_represented() {
        let regions: HashSet<MarketRegion> = MARKET_SOURCES.iter().map(|s| s.region).collect();
        for region in MarketRegion::all() {
            assert!(regions.contains(region), "missing region {region}");
        }

        let categories: HashSet<MarketCategory> =
            MARKET_SOURCES.iter().map(|s| s.category).collect();
        for category in MarketCategory::all() {
            assert!(categories.contains(category), "missing category {category}");
        }
    }

    #[test]
    fn all_urls_are_https_zero_key_and_ids_unique() {
        let mut seen_ids = HashSet::new();
        for spec in MARKET_SOURCES {
            assert!(
                spec.endpoint_url.starts_with("https://"),
                "non-HTTPS URL for {}: {}",
                spec.id,
                spec.endpoint_url
            );
            assert!(spec.zero_key, "source {} must be zero_key", spec.id);
            assert!(seen_ids.insert(spec.id), "duplicate source id: {}", spec.id);
        }
    }

    #[test]
    fn special_header_encoding_and_rate_hints_present() {
        let bnm = MARKET_SOURCES
            .iter()
            .find(|s| s.id == "bnm-exchange-rate")
            .expect("bnm source");
        assert_eq!(bnm.accept_header, Some("application/vnd.BNM.API.v1+json"));

        let cbr = MARKET_SOURCES
            .iter()
            .find(|s| s.id == "cbr-ru-fx-xml")
            .expect("cbr source");
        assert_eq!(cbr.encoding_hint, Some("windows-1251"));

        let edgar = MARKET_SOURCES
            .iter()
            .find(|s| s.id == "sec-edgar-submissions")
            .expect("sec edgar source");
        assert!(edgar.rate_note.contains("User-Agent"));
        assert!(edgar.rate_note.contains("10 req/s"));

        let portwatch = MARKET_SOURCES
            .iter()
            .find(|s| s.id == "imf-portwatch-chokepoints")
            .expect("portwatch source");
        assert!(portwatch.rate_note.contains("200"));
        assert!(portwatch.rate_note.contains("429"));
    }

    #[test]
    fn limit_zero_short_circuits_with_disclaimer() {
        let q = MarketsQuery {
            query: "edgar".to_owned(),
            country: Some("US".to_owned()),
            category: Some(MarketCategory::Filings),
            limit: 0,
            offline: false,
        };
        let report = route_markets(&q);
        assert!(report.sources.is_empty());
        assert_eq!(report.disclaimer, MARKETS_DISCLAIMER);

        let stub = execute_markets_offline_or_stub(&q);
        assert!(stub.sources.is_empty());
        assert!(stub.offline);
        assert_eq!(stub.disclaimer, MARKETS_DISCLAIMER);
    }

    #[test]
    fn route_markets_filters_by_country_category_and_query() {
        let q = MarketsQuery {
            query: "bnm".to_owned(),
            country: Some("my".to_owned()),
            category: Some(MarketCategory::CentralBanks),
            limit: 5,
            offline: false,
        };
        let report = route_markets(&q);
        assert_eq!(report.country.as_deref(), Some("MY"));
        assert_eq!(report.sources.len(), 1);
        assert_eq!(report.sources[0].id, "bnm-exchange-rate");
        assert_eq!(report.disclaimer, MARKETS_DISCLAIMER);
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.contains("application/vnd.BNM.API.v1+json"))
        );

        // UK alias normalizes to GB.
        let uk_sanctions = route_markets(&MarketsQuery {
            query: "fcdo".to_owned(),
            country: Some("uk".to_owned()),
            category: Some(MarketCategory::Sanctions),
            limit: 5,
            offline: false,
        });
        assert_eq!(uk_sanctions.country.as_deref(), Some("GB"));
        assert_eq!(uk_sanctions.sources.len(), 1);
        assert_eq!(uk_sanctions.sources[0].id, "uk-fcdo-sanctions");
    }

    #[test]
    fn detect_portwatch_soft_429_handles_arcgis_and_text_payloads() {
        assert!(detect_portwatch_soft_429(
            r#"{"error":{"code":429,"message":"Too Many Requests","details":[]}}"#
        ));
        assert!(detect_portwatch_soft_429(
            r#"{"error":{"code":500,"message":"Rate limit exceeded for service"}}"#
        ));
        assert!(detect_portwatch_soft_429("HTTP 429 Too Many Requests"));
        assert!(detect_portwatch_soft_429(
            r#"{"message":"Request throttled by gateway"}"#
        ));
        // Valid PortWatch payload containing 429 as normal numeric data must not trigger.
        assert!(!detect_portwatch_soft_429(
            r#"{"features":[{"attributes":{"portcalls":429,"objectId":4290}}]}"#
        ));
        assert!(!detect_portwatch_soft_429(""));
    }

    #[test]
    fn parse_sec_edgar_submissions_count_combines_recent_and_archives() {
        let payload = json!({
            "cik": "0000320193",
            "filings": {
                "recent": {
                    "accessionNumber": ["0001-24-001", "0001-24-002", "0001-24-003"]
                },
                "files": [
                    {"name": "CIK0000320193-submissions-001.json", "filingCount": 1000},
                    {"name": "CIK0000320193-submissions-002.json", "filingCount": 250}
                ]
            }
        });
        assert_eq!(parse_sec_edgar_submissions_count(&payload), 1253);

        let fallback = json!({
            "filings": {
                "recent": { "form": ["10-K", "10-Q"] }
            }
        });
        assert_eq!(parse_sec_edgar_submissions_count(&fallback), 2);
        assert_eq!(parse_sec_edgar_submissions_count(&json!({})), 0);
    }

    #[test]
    fn parse_defillama_protocol_tvl_handles_summary_series_and_chains() {
        let summary = json!({"name": "Aave", "tvl": 18_500_000_000.5});
        assert_eq!(
            parse_defillama_protocol_tvl(&summary),
            Some(("Aave".to_owned(), 18_500_000_000.5))
        );

        let series = json!({
            "name": "Lido",
            "tvl": [
                {"date": 1700000000, "totalLiquidityUSD": 100.0},
                {"date": 1700086400, "totalLiquidityUSD": 250.75}
            ]
        });
        assert_eq!(
            parse_defillama_protocol_tvl(&series),
            Some(("Lido".to_owned(), 250.75))
        );

        let chains = json!({
            "slug": "uniswap",
            "currentChainTvls": {
                "Ethereum": 100.0,
                "Arbitrum": 50.0,
                "Ethereum-borrowed": 999.0,
                "staking": 500.0
            }
        });
        assert_eq!(
            parse_defillama_protocol_tvl(&chains),
            Some(("uniswap".to_owned(), 150.0))
        );

        assert_eq!(parse_defillama_protocol_tvl(&json!({"name": "Bad"})), None);
        assert_eq!(parse_defillama_protocol_tvl(&json!({"tvl": 123.0})), None);
    }

    #[test]
    fn execute_markets_offline_or_stub_marks_offline_and_warns() {
        let report = execute_markets_offline_or_stub(&MarketsQuery::new("portwatch"));
        assert!(report.offline);
        assert_eq!(report.disclaimer, MARKETS_DISCLAIMER);
        assert_eq!(report.sources.len(), 1);
        assert_eq!(report.sources[0].id, "imf-portwatch-chokepoints");
        assert!(report.warnings.iter().any(|w| w.contains("Offline/stub")));
        assert!(
            report
                .warnings
                .iter()
                .any(|w| w.contains("detect_portwatch_soft_429"))
        );
    }

    #[test]
    fn bcrp_text_html_bcra_v4_ethbeat_and_sanctions_specs_verified() {
        let bcrp_report = route_markets(&MarketsQuery {
            query: "bcrp".to_owned(),
            country: Some("PE".to_owned()),
            category: Some(MarketCategory::CentralBanks),
            limit: 5,
            offline: false,
        });
        assert_eq!(bcrp_report.sources.len(), 1);
        assert!(bcrp_report.sources[0].rate_note.contains("text/html"));
        assert!(bcrp_report.warnings.iter().any(|w| w.contains("text/html")));

        let bcra = MARKET_SOURCES
            .iter()
            .find(|s| s.id == "bcra-monetarias")
            .expect("bcra source");
        assert!(bcra.endpoint_url.contains("/v4.0/"));

        for id in [
            "openfigi-mapping",
            "gleif-lei-records",
            "ofac-sdn-xml",
            "un-sc-sanctions",
            "uk-fcdo-sanctions",
            "ethbeat-l2",
        ] {
            assert!(
                MARKET_SOURCES.iter().any(|s| s.id == id),
                "missing expected market source '{id}'"
            );
        }
    }

    #[test]
    fn decode_windows_1251_decodes_cbr_cyrillic_and_punctuation() {
        // XML snippet with ASCII header + Cyrillic "Доллар США" + Euro + undefined 0x98.
        let raw: &[u8] = &[
            b'<', b'N', b'>', 0xC4, 0xEE, 0xEB, 0xEB, 0xE0, 0xF0, b' ', 0xD1, 0xD8, 0xC0, b'<',
            b'/', b'N', b'>', b' ', 0x88, b' ', 0xA8, 0xB8, b' ', 0x98, b' ', 0xB9,
        ];
        assert_eq!(
            decode_windows_1251(raw),
            "<N>Доллар США</N> € Ёё \u{FFFD} №"
        );
        assert_eq!(decode_windows_1251(b""), "");
        assert_eq!(decode_windows_1251(b"89,5000"), "89,5000");
    }

    #[test]
    fn detect_portwatch_soft_429_edge_cases() {
        // String "429" code and nested error details array/string.
        assert!(detect_portwatch_soft_429(
            r#"{"error":{"code":"429","message":"Error","details":[]}}"#
        ));
        assert!(detect_portwatch_soft_429(
            r#"{"error":{"code":500,"message":"Service failure","details":["Quota exceeded for layer"]}}"#
        ));
        assert!(detect_portwatch_soft_429(
            r#"{"error":{"code":503,"message":"Busy","details":"rate-limit active"}}"#
        ));
        assert!(detect_portwatch_soft_429(
            "Upstream error: status 429 from ArcGIS"
        ));
        // Benign JSON containing "429" in an unrelated string field.
        assert!(!detect_portwatch_soft_429(
            r#"{"features":[{"attributes":{"name":"Route 429","value":12.3}}]}"#
        ));
    }
}
