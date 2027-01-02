// SPDX-License-Identifier: AGPL-3.0-only
#![forbid(unsafe_code)]
//! Zero-key public product recalls, consumer safety, health labels, drug pricing,
//! financial complaints, and Open Food Facts Yuka-style 0–100 scoring (`bs safety`).
//!
//! Sources covered (all public, zero mandatory API keys):
//! - **openFDA**: drug, food, and device enforcement recalls (`api.fda.gov`)
//! - **DailyMed v2**: FDA Structured Product Labels (`dailymed.nlm.nih.gov`)
//! - **RxNorm**: NLM drug terminology & RxCUI lookup (`rxnav.nlm.nih.gov`)
//! - **CPSC**: US Consumer Product Safety Commission recalls (`saferproducts.gov`)
//! - **NHTSA**: US vehicle recalls (`api.nhtsa.gov`)
//! - **CFPB**: Consumer Financial Protection Bureau complaints (`consumerfinance.gov`)
//! - **Medicaid NADAC**: National Average Drug Acquisition Cost (`data.medicaid.gov`)
//! - **Open Food Facts**: deterministic Yuka-style 0–100 score calculator & parser
//!
//! Zero personal-data scraping, zero CAPTCHA bypasses, zero mandatory API keys.
//! Every [`SafetyReport`] and formatted output carries [`SAFETY_DISCLAIMER`].

use std::fmt;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Instant;

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::{PlatformDiagnostic, SocialError, SocialResult};
use crate::util::{api_get, elapsed_ms, encode_param, fetch_text, truncate_chars};

/// Mandatory non-medical / non-financial-advice disclaimer on every [`SafetyReport`].
pub const SAFETY_DISCLAIMER: &str = "Informational public safety data only. This output is NOT medical, legal, or financial advice. Always consult a qualified healthcare professional, manufacturer recall notice, or official regulator before taking action.";

/// Default maximum safety records returned per query.
pub const DEFAULT_SAFETY_LIMIT: usize = 15;

/// Hard upper bound for safety record limits.
pub const MAX_SAFETY_LIMIT: usize = 50;

/// openFDA food/drug/device enforcement base URL.
pub const OPENFDA_BASE_URL: &str = "https://api.fda.gov";

/// DailyMed v2 SPL JSON API URL.
pub const DAILYMED_SPLS_URL: &str = "https://dailymed.nlm.nih.gov/dailymed/services/v2/spls.json";

/// NLM RxNorm drug lookup JSON API URL.
pub const RXNORM_DRUGS_URL: &str = "https://rxnav.nlm.nih.gov/REST/drugs.json";

/// US CPSC SaferProducts Recall REST API URL.
pub const CPSC_RECALLS_URL: &str = "https://www.saferproducts.gov/RestWebServices/Recall";

/// US NHTSA vehicle recalls API base URL.
pub const NHTSA_RECALLS_URL: &str = "https://api.nhtsa.gov/recalls/recallsByVehicle";

/// US CFPB consumer complaint search API URL.
pub const CFPB_COMPLAINTS_URL: &str =
    "https://www.consumerfinance.gov/data-research/consumer-complaints/search/api/v1/";

/// US Medicaid NADAC datastore search API URL.
pub const MEDICAID_NADAC_URL: &str =
    "https://data.medicaid.gov/api/1/datastore/query/dfd914c4-0b44-41c8-856f-6d1e8b12a1c4/0";

/// Open Food Facts v2 product API base URL.
pub const OPEN_FOOD_FACTS_PRODUCT_URL: &str = "https://world.openfoodfacts.org/api/v2/product";

/// Health Canada Recalls and Safety Alerts JSON API URL.
pub const HEALTH_CANADA_RECALLS_URL: &str =
    "https://healthycanadians.gc.ca/recall-alert-rappel-avis/api/search";

/// UK Food Standards Agency (FSA) Food Alerts JSON API URL.
pub const UK_FSA_ALERTS_URL: &str = "https://data.food.gov.uk/food-alerts/id";

/// World region for filtering global consumer safety sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SafetyRegion {
    /// Global / intergovernmental sources.
    Global,
    /// North and South America (US, Canada).
    Americas,
    /// Europe (UK, EU).
    Europe,
    /// Asia (India, Singapore, Japan, Hong Kong).
    Asia,
    /// Oceania (Australia, New Zealand).
    Oceania,
    /// Africa (South Africa).
    Africa,
}

impl SafetyRegion {
    /// All supported regions in canonical order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::Global,
            Self::Americas,
            Self::Europe,
            Self::Asia,
            Self::Oceania,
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
            Self::Asia => "asia",
            Self::Oceania => "oceania",
            Self::Africa => "africa",
        }
    }

    /// Parses a region slug or common alias.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let norm = input.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match norm.as_str() {
            "global" | "world" | "intl" | "international" => Some(Self::Global),
            "americas" | "america" | "na" | "north-america" | "south-america" => {
                Some(Self::Americas)
            }
            "europe" | "eu" | "emea" => Some(Self::Europe),
            "asia" | "apac" => Some(Self::Asia),
            "oceania" | "anz" => Some(Self::Oceania),
            "africa" => Some(Self::Africa),
            _ => None,
        }
    }
}

impl fmt::Display for SafetyRegion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SafetyRegion {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            SocialError::InvalidInput(format!(
                "unknown safety region '{s}'; expected one of: global, americas, europe, asia, oceania, africa"
            ))
        })
    }
}

/// Static descriptor for a zero-key global consumer safety source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct SafetySourceEntry {
    /// Stable unique source identifier.
    pub id: &'static str,
    /// Official display name.
    pub name: &'static str,
    /// World region.
    pub region: SafetyRegion,
    /// ISO-2 country code (`US`, `CA`, `GB`, `AU`, `IN`, `SG`, `JP`, `HK`, `ZA`) or `EU`/`GLOBAL`.
    pub country: &'static str,
    /// Primary safety category.
    pub kind: SafetyCategory,
    /// Wire format (`json`, `rss`, `atom`).
    pub format: &'static str,
    /// Canonical endpoint URL.
    pub url: &'static str,
    /// Whether the endpoint requires zero API keys.
    pub zero_key: bool,
}

/// Embedded registry of zero-key public consumer safety sources across all continents.
pub const SAFETY_SOURCE_REGISTRY: &[SafetySourceEntry] = &[
    // Americas
    SafetySourceEntry {
        id: "us-openfda-food",
        name: "US openFDA Food Enforcement",
        region: SafetyRegion::Americas,
        country: "US",
        kind: SafetyCategory::FoodRecall,
        format: "json",
        url: "https://api.fda.gov/food/enforcement.json",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "us-openfda-drug",
        name: "US openFDA Drug Enforcement",
        region: SafetyRegion::Americas,
        country: "US",
        kind: SafetyCategory::DrugRecall,
        format: "json",
        url: "https://api.fda.gov/drug/enforcement.json",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "us-openfda-device",
        name: "US openFDA Device Enforcement",
        region: SafetyRegion::Americas,
        country: "US",
        kind: SafetyCategory::DeviceRecall,
        format: "json",
        url: "https://api.fda.gov/device/enforcement.json",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "us-dailymed",
        name: "US DailyMed v2 SPL Labels",
        region: SafetyRegion::Americas,
        country: "US",
        kind: SafetyCategory::DrugLabel,
        format: "json",
        url: DAILYMED_SPLS_URL,
        zero_key: true,
    },
    SafetySourceEntry {
        id: "us-rxnorm",
        name: "US NLM RxNorm",
        region: SafetyRegion::Americas,
        country: "US",
        kind: SafetyCategory::RxNorm,
        format: "json",
        url: RXNORM_DRUGS_URL,
        zero_key: true,
    },
    SafetySourceEntry {
        id: "us-cpsc",
        name: "US CPSC SaferProducts Recalls",
        region: SafetyRegion::Americas,
        country: "US",
        kind: SafetyCategory::ProductRecall,
        format: "json",
        url: CPSC_RECALLS_URL,
        zero_key: true,
    },
    SafetySourceEntry {
        id: "us-nhtsa",
        name: "US NHTSA Vehicle Recalls",
        region: SafetyRegion::Americas,
        country: "US",
        kind: SafetyCategory::VehicleRecall,
        format: "json",
        url: NHTSA_RECALLS_URL,
        zero_key: true,
    },
    SafetySourceEntry {
        id: "us-cfpb",
        name: "US CFPB Consumer Complaints",
        region: SafetyRegion::Americas,
        country: "US",
        kind: SafetyCategory::FinancialComplaint,
        format: "json",
        url: CFPB_COMPLAINTS_URL,
        zero_key: true,
    },
    SafetySourceEntry {
        id: "us-medicaid-nadac",
        name: "US Medicaid NADAC Drug Pricing",
        region: SafetyRegion::Americas,
        country: "US",
        kind: SafetyCategory::DrugPricing,
        format: "json",
        url: MEDICAID_NADAC_URL,
        zero_key: true,
    },
    SafetySourceEntry {
        id: "ca-health-canada-recalls",
        name: "Health Canada Recalls and Safety Alerts",
        region: SafetyRegion::Americas,
        country: "CA",
        kind: SafetyCategory::ProductRecall,
        format: "json",
        url: HEALTH_CANADA_RECALLS_URL,
        zero_key: true,
    },
    // Europe
    SafetySourceEntry {
        id: "gb-fsa-food-alerts",
        name: "UK Food Standards Agency (FSA) Food Alerts",
        region: SafetyRegion::Europe,
        country: "GB",
        kind: SafetyCategory::FoodRecall,
        format: "json",
        url: UK_FSA_ALERTS_URL,
        zero_key: true,
    },
    SafetySourceEntry {
        id: "gb-mhra-alerts",
        name: "UK MHRA Alerts and Recalls",
        region: SafetyRegion::Europe,
        country: "GB",
        kind: SafetyCategory::DrugRecall,
        format: "atom",
        url: "https://www.gov.uk/drug-device-alerts.atom",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "eu-safety-gate",
        name: "EU Safety Gate (RAPEX)",
        region: SafetyRegion::Europe,
        country: "EU",
        kind: SafetyCategory::ProductRecall,
        format: "rss",
        url: "https://ec.europa.eu/safety-gate-alerts/public/rss/weeklyReports",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "eu-rasff",
        name: "EU RASFF Food and Feed Safety Alerts",
        region: SafetyRegion::Europe,
        country: "EU",
        kind: SafetyCategory::FoodRecall,
        format: "rss",
        url: "https://webgate.ec.europa.eu/rasff-window/backend/public/notification/rss/",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "eu-ema-alerts",
        name: "European Medicines Agency (EMA) News & Alerts",
        region: SafetyRegion::Europe,
        country: "EU",
        kind: SafetyCategory::DrugRecall,
        format: "rss",
        url: "https://www.ema.europa.eu/en/news.xml",
        zero_key: true,
    },
    // Asia
    SafetySourceEntry {
        id: "in-fssai",
        name: "India FSSAI Food Safety Updates",
        region: SafetyRegion::Asia,
        country: "IN",
        kind: SafetyCategory::FoodRecall,
        format: "rss",
        url: "https://www.fssai.gov.in/cms/food-safety-alerts.php",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "in-cdsco",
        name: "India CDSCO Drug & Medical Device Alerts",
        region: SafetyRegion::Asia,
        country: "IN",
        kind: SafetyCategory::DrugRecall,
        format: "rss",
        url: "https://cdsco.gov.in/opencms/opencms/en/Notifications/Alerts/",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "sg-sfa-recalls",
        name: "Singapore Food Agency (SFA) Recalls",
        region: SafetyRegion::Asia,
        country: "SG",
        kind: SafetyCategory::FoodRecall,
        format: "rss",
        url: "https://www.sfa.gov.sg/food-information/food-safety-alerts-and-recalls",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "jp-caa-mhlw-recalls",
        name: "Japan CAA / MHLW Recall Information",
        region: SafetyRegion::Asia,
        country: "JP",
        kind: SafetyCategory::ProductRecall,
        format: "rss",
        url: "https://www.recall.caa.go.jp/rss/index.xml",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "hk-cfs-alerts",
        name: "Hong Kong Centre for Food Safety (CFS) Alerts",
        region: SafetyRegion::Asia,
        country: "HK",
        kind: SafetyCategory::FoodRecall,
        format: "rss",
        url: "https://www.cfs.gov.hk/english/whatsnew/whatsnew_fa/rss.xml",
        zero_key: true,
    },
    // Oceania
    SafetySourceEntry {
        id: "au-accc-product-safety",
        name: "Australia ACCC Product Safety Recalls",
        region: SafetyRegion::Oceania,
        country: "AU",
        kind: SafetyCategory::ProductRecall,
        format: "rss",
        url: "https://www.productsafety.gov.au/rss/recalls.xml",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "au-tga-alerts",
        name: "Australia TGA Safety Alerts",
        region: SafetyRegion::Oceania,
        country: "AU",
        kind: SafetyCategory::DrugRecall,
        format: "rss",
        url: "https://www.tga.gov.au/feeds/alerts.xml",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "au-fsanz-recalls",
        name: "FSANZ Food Recalls (Australia & New Zealand)",
        region: SafetyRegion::Oceania,
        country: "AU",
        kind: SafetyCategory::FoodRecall,
        format: "rss",
        url: "https://www.foodstandards.gov.au/industry/foodrecalls/rss",
        zero_key: true,
    },
    // Africa & Global
    SafetySourceEntry {
        id: "za-sahpra-alerts",
        name: "South Africa SAHPRA Safety Alerts",
        region: SafetyRegion::Africa,
        country: "ZA",
        kind: SafetyCategory::DrugRecall,
        format: "rss",
        url: "https://www.sahpra.org.za/feed/",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "global-who-medical-alerts",
        name: "WHO Medical Product Alerts",
        region: SafetyRegion::Global,
        country: "GLOBAL",
        kind: SafetyCategory::DrugRecall,
        format: "rss",
        url: "https://www.who.int/rss-feeds/news-english.xml",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "global-open-food-facts",
        name: "Open Food Facts Product Database",
        region: SafetyRegion::Global,
        country: "GLOBAL",
        kind: SafetyCategory::FoodScore,
        format: "json",
        url: OPEN_FOOD_FACTS_PRODUCT_URL,
        zero_key: true,
    },
];

/// Normalizes a user- or agent-supplied country code or alias into a canonical
/// safety registry code (`US`, `CA`, `GB`, `EU`, `IN`, `SG`, `JP`, `HK`, `AU`,
/// `NZ`, `ZA`, `GLOBAL`).
///
/// Trims whitespace and surrounding/internal punctuation, handles case-insensitive
/// aliases (e.g. `"U.S."` -> `"US"`, `"United Kingdom"` / `"England"` -> `"GB"`,
/// `"European Union"` -> `"EU"`), and returns `None` for empty or unrecognized input.
#[must_use]
pub fn normalize_safety_country(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut cleaned = String::with_capacity(trimmed.len());
    let mut pending_space = false;
    for ch in trimmed.chars() {
        if ch.is_ascii_alphanumeric() {
            if pending_space && !cleaned.is_empty() {
                cleaned.push(' ');
            }
            cleaned.push(ch.to_ascii_uppercase());
            pending_space = false;
        } else if ch.is_whitespace() || ch == '-' || ch == '_' || ch == '/' {
            pending_space = true;
        }
    }
    if cleaned.is_empty() {
        return None;
    }
    let canonical = match cleaned.as_str() {
        "US"
        | "USA"
        | "U S"
        | "U S A"
        | "UNITED STATES"
        | "UNITED STATES OF AMERICA"
        | "AMERICA" => "US",
        "CA" | "CAN" | "CANADA" => "CA",
        "GB" | "GBR" | "UK" | "U K" | "UNITED KINGDOM" | "GREAT BRITAIN" | "BRITAIN"
        | "ENGLAND" | "SCOTLAND" | "WALES" | "NORTHERN IRELAND" => "GB",
        "EU" | "EEA" | "EUROPE" | "EUROPEAN UNION" => "EU",
        "IN" | "IND" | "INDIA" | "BHARAT" => "IN",
        "SG" | "SGP" | "SINGAPORE" => "SG",
        "JP" | "JPN" | "JAPAN" => "JP",
        "HK" | "HKG" | "HONG KONG" | "HONGKONG" => "HK",
        "AU" | "AUS" | "AUSTRALIA" => "AU",
        "NZ" | "NZL" | "NEW ZEALAND" | "AOTEAROA" => "NZ",
        "ZA" | "ZAF" | "SOUTH AFRICA" => "ZA",
        "GLOBAL" | "WORLD" | "WORLDWIDE" | "INTL" | "INTERNATIONAL" | "WHO" => "GLOBAL",
        _ => return None,
    };
    Some(canonical.to_string())
}

/// Returns the [`SafetyRegion`] corresponding to a canonical ISO-2 country code
/// or common country alias.
#[must_use]
pub fn region_for_country(iso2: &str) -> Option<SafetyRegion> {
    let canonical = normalize_safety_country(iso2)?;
    match canonical.as_str() {
        "US" | "CA" => Some(SafetyRegion::Americas),
        "GB" | "EU" => Some(SafetyRegion::Europe),
        "IN" | "SG" | "JP" | "HK" => Some(SafetyRegion::Asia),
        "AU" | "NZ" => Some(SafetyRegion::Oceania),
        "ZA" => Some(SafetyRegion::Africa),
        "GLOBAL" => Some(SafetyRegion::Global),
        _ => None,
    }
}

/// Lists registered zero-key safety sources filtered by optional region and/or country code.
///
/// Accepts common aliases such as `"UK"` / `"United Kingdom"` for `"GB"` and
/// `"USA"` / `"U.S."` for `"US"`.
#[must_use]
pub fn list_safety_sources(
    region: Option<SafetyRegion>,
    country: Option<&str>,
) -> Vec<SafetySourceEntry> {
    let norm_country = country
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(|c| normalize_safety_country(c).unwrap_or_else(|| c.to_ascii_uppercase()));
    SAFETY_SOURCE_REGISTRY
        .iter()
        .copied()
        .filter(|entry| region.is_none_or(|r| entry.region == r))
        .filter(|entry| {
            norm_country
                .as_deref()
                .is_none_or(|cc| entry.country.eq_ignore_ascii_case(cc))
        })
        .collect()
}

/// Curated additional zero-key international consumer, food, and medical safety endpoints.
pub const GLOBAL_SAFETY_ENDPOINTS: &[SafetySourceEntry] = &[
    SafetySourceEntry {
        id: "nz-medsafe-alerts",
        name: "New Zealand Medsafe Safety Alerts",
        region: SafetyRegion::Oceania,
        country: "NZ",
        kind: SafetyCategory::DrugRecall,
        format: "rss",
        url: "https://www.medsafe.govt.nz/hot/RSS/rss.xml",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "nz-mpi-food-recalls",
        name: "New Zealand MPI Food Recalls",
        region: SafetyRegion::Oceania,
        country: "NZ",
        kind: SafetyCategory::FoodRecall,
        format: "rss",
        url: "https://www.mpi.govt.nz/news/rss-feeds/",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "fr-rappelconso",
        name: "France RappelConso Public Product Recalls",
        region: SafetyRegion::Europe,
        country: "FR",
        kind: SafetyCategory::ProductRecall,
        format: "json",
        url: "https://data.economie.gouv.fr/api/explore/v2.1/catalog/datasets/rappelconso0/records",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "de-lebensmittelwarnung",
        name: "Germany Lebensmittelwarnung Food Alerts",
        region: SafetyRegion::Europe,
        country: "DE",
        kind: SafetyCategory::FoodRecall,
        format: "rss",
        url: "https://www.lebensmittelwarnung.de/",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "ie-fsai-alerts",
        name: "Ireland FSAI Food Alerts",
        region: SafetyRegion::Europe,
        country: "IE",
        kind: SafetyCategory::FoodRecall,
        format: "rss",
        url: "https://www.fsai.ie/news-and-alerts/food-alerts",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "ch-blv-recalls",
        name: "Switzerland FSVO/BLV Public Recalls",
        region: SafetyRegion::Europe,
        country: "CH",
        kind: SafetyCategory::FoodRecall,
        format: "rss",
        url: "https://www.blv.admin.ch/blv/en/home/lebensmittel-und-ernaehrung/rueckrufe-und-oeffentliche-warnungen.html",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "br-anvisa-alerts",
        name: "Brazil ANVISA Health & Safety Alerts",
        region: SafetyRegion::Americas,
        country: "BR",
        kind: SafetyCategory::DrugRecall,
        format: "rss",
        url: "https://www.gov.br/anvisa/pt-br/assuntos/fiscalizacao-e-monitoramento/notificacoes",
        zero_key: true,
    },
    SafetySourceEntry {
        id: "kr-mfds-recalls",
        name: "South Korea MFDS Food & Drug Safety",
        region: SafetyRegion::Asia,
        country: "KR",
        kind: SafetyCategory::DrugRecall,
        format: "rss",
        url: "https://www.mfds.go.kr/eng/index.do",
        zero_key: true,
    },
];

/// Lists additional global zero-key safety endpoints filtered by optional region and/or country.
#[must_use]
pub fn list_global_safety_endpoints(
    region: Option<SafetyRegion>,
    country: Option<&str>,
) -> Vec<&'static SafetySourceEntry> {
    let norm_country = country
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .map(|c| normalize_safety_country(c).unwrap_or_else(|| c.to_ascii_uppercase()));
    GLOBAL_SAFETY_ENDPOINTS
        .iter()
        .filter(|entry| region.is_none_or(|r| entry.region == r))
        .filter(|entry| {
            norm_country
                .as_deref()
                .is_none_or(|cc| entry.country.eq_ignore_ascii_case(cc))
        })
        .collect()
}

/// Returns total curated zero-key consumer safety endpoints across primary and global registries.
#[must_use]
pub fn zero_key_safety_endpoint_count() -> usize {
    SAFETY_SOURCE_REGISTRY.iter().filter(|e| e.zero_key).count()
        + GLOBAL_SAFETY_ENDPOINTS
            .iter()
            .filter(|e| e.zero_key)
            .count()
}

/// Category of safety / recall / consumer-health lookup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SafetyCategory {
    /// Fan out across openFDA drug, food, and device enforcement recalls (`auto`/`all`).
    All,
    /// openFDA food enforcement recalls.
    FoodRecall,
    /// openFDA drug enforcement recalls.
    DrugRecall,
    /// openFDA medical device enforcement recalls.
    DeviceRecall,
    /// DailyMed v2 FDA drug label search.
    DrugLabel,
    /// NLM RxNorm drug name/RxCUI lookup.
    RxNorm,
    /// CPSC consumer product recalls.
    ProductRecall,
    /// NHTSA motor vehicle recalls.
    VehicleRecall,
    /// CFPB consumer financial complaints.
    FinancialComplaint,
    /// Medicaid NADAC drug acquisition cost pricing.
    DrugPricing,
    /// Open Food Facts barcode / Yuka-style food score.
    FoodScore,
}

impl SafetyCategory {
    /// Canonical kebab-case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::FoodRecall => "food-recall",
            Self::DrugRecall => "drug-recall",
            Self::DeviceRecall => "device-recall",
            Self::DrugLabel => "drug-label",
            Self::RxNorm => "rxnorm",
            Self::ProductRecall => "product-recall",
            Self::VehicleRecall => "vehicle-recall",
            Self::FinancialComplaint => "financial-complaint",
            Self::DrugPricing => "drug-pricing",
            Self::FoodScore => "food-score",
        }
    }

    /// Parses a safety category slug or common alias.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let norm = input.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match norm.as_str() {
            "all" | "auto" | "any" | "fda" | "recalls" => Some(Self::All),
            "food-recall" | "food" | "fda-food" => Some(Self::FoodRecall),
            "drug-recall" | "drug" | "fda-drug" => Some(Self::DrugRecall),
            "device-recall" | "device" | "fda-device" => Some(Self::DeviceRecall),
            "drug-label" | "dailymed" | "spl" | "label" => Some(Self::DrugLabel),
            "rxnorm" | "rxcui" => Some(Self::RxNorm),
            "product-recall" | "product" | "cpsc" => Some(Self::ProductRecall),
            "vehicle-recall" | "vehicle" | "car" | "nhtsa" => Some(Self::VehicleRecall),
            "financial-complaint" | "complaint" | "complaints" | "cfpb" => {
                Some(Self::FinancialComplaint)
            }
            "drug-pricing" | "nadac" | "pricing" => Some(Self::DrugPricing),
            "food-score" | "yuka" | "off" | "open-food-facts" | "barcode" => Some(Self::FoodScore),
            _ => None,
        }
    }
}

impl fmt::Display for SafetyCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for SafetyCategory {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            SocialError::InvalidInput(format!(
                "unknown safety category '{s}'; expected one of: auto, all, food-recall, drug-recall, device-recall, drug-label, rxnorm, product-recall, vehicle-recall, financial-complaint, drug-pricing, food-score"
            ))
        })
    }
}

/// Query parameters for [`search_safety`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafetyQuery {
    /// Free-text query (product, drug, company, or barcode for `FoodScore`).
    pub query: String,
    /// Safety category to query.
    pub category: SafetyCategory,
    /// Maximum records returned (`1..=50`).
    pub limit: usize,
    /// Optional vehicle model year for `VehicleRecall` (`make model` in `query`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_year: Option<u16>,
    /// Optional country filter (e.g. `US`, `CA`, `GB`, `AU`, `IN`, `SG`, `JP`, `HK`, `ZA`, `EU`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub country: Option<String>,
    /// Optional world region filter (`global`, `americas`, `europe`, `asia`, `oceania`, `africa`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub region: Option<SafetyRegion>,
    /// Trim summaries for compact context output.
    pub text_only: bool,
}

impl SafetyQuery {
    /// Creates a new [`SafetyQuery`] with default limit (`15`).
    #[must_use]
    pub fn new(query: impl Into<String>, category: SafetyCategory) -> Self {
        Self {
            query: query.into(),
            category,
            limit: DEFAULT_SAFETY_LIMIT,
            model_year: None,
            country: None,
            region: None,
            text_only: false,
        }
    }

    /// Sets the result limit, clamped to `1..=50`.
    #[must_use]
    pub fn with_limit(mut self, limit: usize) -> Self {
        self.limit = limit.clamp(1, MAX_SAFETY_LIMIT);
        self
    }

    /// Sets the vehicle model year for NHTSA lookups.
    #[must_use]
    pub fn with_model_year(mut self, year: Option<u16>) -> Self {
        self.model_year = year;
        self
    }

    /// Sets the optional country code filter (`US`, `CA`, `GB`, `AU`, etc.).
    #[must_use]
    pub fn with_country(mut self, country: Option<String>) -> Self {
        self.country = country
            .map(|c| c.trim().to_ascii_uppercase())
            .filter(|c| !c.is_empty());
        self
    }

    /// Sets the optional world region filter.
    #[must_use]
    pub fn with_region(mut self, region: Option<SafetyRegion>) -> Self {
        self.region = region;
        self
    }

    /// Enables compact text-only summaries.
    #[must_use]
    pub fn with_text_only(mut self, text_only: bool) -> Self {
        self.text_only = text_only;
        self
    }
}

/// Normalized safety, recall, label, pricing, or complaint record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafetyRecord {
    /// Source identifier (e.g. `"openfda-food"`, `"cpsc"`, `"nhtsa"`).
    pub source: String,
    /// Safety category.
    pub category: SafetyCategory,
    /// Concise title or product description.
    pub title: String,
    /// Official identifier (recall number, campaign number, SETID, RxCUI, complaint ID, NDC).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identifier: Option<String>,
    /// Official source link if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Classification, status, severity, or unit price string.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status_or_severity: Option<String>,
    /// Report, initiation, or effective date string if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub published: Option<String>,
    /// Concise reason, remedy, or narrative summary.
    pub summary: String,
    /// Recalling firm, manufacturer, or company if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub firm_or_company: Option<String>,
}

/// Point-by-point breakdown of a deterministic Yuka-style Open Food Facts score (0–100).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodScoreBreakdown {
    /// Base nutritional quality points from Nutri-Score (`A=90, B=75, C=55, D=35, E=15, unknown=50`).
    pub nutrition_base: i32,
    /// Additive penalty (`-6` per additive, capped at `-30`).
    pub additives_penalty: i32,
    /// Ultra-processing penalty from NOVA group (`1=0, 2=-5, 3=-15, 4=-25`).
    pub nova_penalty: i32,
    /// Organic certification bonus (`+10` when organic).
    pub organic_bonus: i32,
    /// Unclamped raw total.
    pub raw_score: i32,
    /// Final clamped score in `0..=100`.
    pub score: u8,
}

/// Full Open Food Facts product assessment with deterministic 0–100 Yuka-style score.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoodSafetyScore {
    /// Product barcode (GTIN/EAN/UPC).
    pub barcode: String,
    /// Product display name.
    pub product_name: String,
    /// Brands string if present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brands: Option<String>,
    /// Nutri-Score grade (`a`..`e`) if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nutriscore_grade: Option<String>,
    /// NOVA food-processing group (`1`..`4`) if available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nova_group: Option<u8>,
    /// Number of declared food additives (`additives_tags`).
    pub additives_count: usize,
    /// Whether the product carries an organic label (`en:organic` / `organic`).
    pub is_organic: bool,
    /// Final deterministic score (`0..=100`).
    pub score: u8,
    /// Human-readable rating tier (`"Excellent"`, `"Good"`, `"Mediocre"`, `"Poor"`).
    pub grade: String,
    /// Component score breakdown.
    pub breakdown: FoodScoreBreakdown,
}

/// Envelope returned by [`search_safety`], always carrying [`SAFETY_DISCLAIMER`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafetyReport {
    /// Normalized query string.
    pub query: String,
    /// Category queried.
    pub category: SafetyCategory,
    /// Returned safety records.
    pub items: Vec<SafetyRecord>,
    /// Optional Open Food Facts Yuka-style score (populated for `FoodScore`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub food_score: Option<FoodSafetyScore>,
    /// Non-fatal warnings from partial upstream failures.
    pub warnings: Vec<PlatformDiagnostic>,
    /// Total elapsed milliseconds.
    pub elapsed_ms: u64,
    /// Mandatory non-medical / non-financial-advice disclaimer.
    pub disclaimer: String,
}

impl SafetyReport {
    /// Formats the report as concise Markdown, always including [`SAFETY_DISCLAIMER`].
    #[must_use]
    pub fn format_markdown(&self) -> String {
        let mut out = String::new();
        out.push_str(&format!(
            "# Safety Report ({}): {}\n\n",
            self.category, self.query
        ));
        out.push_str(&format!("> **Disclaimer:** {}\n\n", self.disclaimer));
        if let Some(fs) = &self.food_score {
            out.push_str(&format!(
                "**{}** (`{}`) — Score: **{}/100 ({})** | Nutri-Score: {} | NOVA: {} | Additives: {} | Organic: {}\n\n",
                fs.product_name,
                fs.barcode,
                fs.score,
                fs.grade,
                fs.nutriscore_grade.as_deref().unwrap_or("n/a"),
                fs.nova_group
                    .map(|g| g.to_string())
                    .unwrap_or_else(|| "n/a".to_string()),
                fs.additives_count,
                if fs.is_organic { "yes" } else { "no" }
            ));
        }
        for (idx, rec) in self.items.iter().enumerate() {
            let id = rec
                .identifier
                .as_deref()
                .map(|i| format!(" `{i}`"))
                .unwrap_or_default();
            let sev = rec
                .status_or_severity
                .as_deref()
                .map(|s| format!(" [{s}]"))
                .unwrap_or_default();
            out.push_str(&format!("{}. **{}**{}{}\n", idx + 1, rec.title, id, sev));
            if !rec.summary.is_empty() {
                out.push_str(&format!("   {}\n", rec.summary));
            }
        }
        if !self.warnings.is_empty() {
            out.push_str("## Warnings\n\n");
            for warn in &self.warnings {
                out.push_str(&format!("- {warn:?}\n"));
            }
            out.push('\n');
        }
        out
    }
}

/// Computes a deterministic Yuka-style 0–100 food quality score from public Open Food Facts fields.
#[must_use]
pub fn calculate_yuka_score(
    nutriscore_grade: Option<&str>,
    nova_group: Option<u8>,
    additives_count: usize,
    is_organic: bool,
) -> FoodScoreBreakdown {
    let nutrition_base = match nutriscore_grade
        .map(|g| g.trim().to_ascii_lowercase())
        .as_deref()
    {
        Some("a") => 90,
        Some("b") => 75,
        Some("c") => 55,
        Some("d") => 35,
        Some("e") => 15,
        _ => 50,
    };
    let nova_penalty = match nova_group {
        Some(1) => 0,
        Some(2) => -5,
        Some(3) => -15,
        Some(4) => -25,
        _ => 0,
    };
    let additives_penalty = -(i32::try_from(additives_count.min(5)).unwrap_or(5) * 6);
    let organic_bonus = if is_organic { 10 } else { 0 };
    let raw_score = nutrition_base + nova_penalty + additives_penalty + organic_bonus;
    let score = u8::try_from(raw_score.clamp(0, 100)).unwrap_or(0);
    FoodScoreBreakdown {
        nutrition_base,
        additives_penalty,
        nova_penalty,
        organic_bonus,
        raw_score,
        score,
    }
}

/// Maps a 0–100 Yuka-style score to a human-readable quality tier.
#[must_use]
pub const fn yuka_grade(score: u8) -> &'static str {
    if score >= 75 {
        "Excellent"
    } else if score >= 50 {
        "Good"
    } else if score >= 25 {
        "Mediocre"
    } else {
        "Poor"
    }
}

/// Quotes multi-word Lucene queries safely for openFDA `search=` parameters.
fn quote_openfda_query(query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() || trimmed.contains(':') {
        return trimmed.to_string();
    }
    let cleaned = trimmed.replace('"', "");
    if cleaned.contains(char::is_whitespace) {
        format!("\"{cleaned}\"")
    } else {
        cleaned
    }
}

/// Builds the official openFDA enforcement recall JSON URL (`drug`, `food`, or `device`).
#[must_use]
pub fn build_openfda_enforcement_url(endpoint: &str, query: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_SAFETY_LIMIT);
    let safe_query = quote_openfda_query(query);
    format!(
        "{OPENFDA_BASE_URL}/{endpoint}/enforcement.json?search={}&limit={clamped}",
        encode_param(&safe_query)
    )
}

/// Additional structured openFDA API endpoints (v0.5.5 `SCI-01`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenFdaEndpoint {
    /// Drug adverse events (`drug/event.json`).
    Event,
    /// Drug product labeling (`drug/label.json`).
    Label,
    /// Drugs@FDA approvals (`drug/drugsfda.json`).
    DrugsFda,
    /// Device 510(k) clearances (`device/510k.json`).
    FiveTenK,
    /// National Drug Code directory (`drug/ndc.json`).
    Ndc,
}

impl OpenFdaEndpoint {
    /// Relative API path under [`OPENFDA_BASE_URL`].
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Event => "drug/event.json",
            Self::Label => "drug/label.json",
            Self::DrugsFda => "drug/drugsfda.json",
            Self::FiveTenK => "device/510k.json",
            Self::Ndc => "drug/ndc.json",
        }
    }

    /// Canonical short slug (`event`, `label`, `drugsfda`, `510k`, `ndc`).
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Event => "event",
            Self::Label => "label",
            Self::DrugsFda => "drugsfda",
            Self::FiveTenK => "510k",
            Self::Ndc => "ndc",
        }
    }

    /// Source identifier attached to [`SafetyRecord`].
    #[must_use]
    pub const fn source_name(self) -> &'static str {
        match self {
            Self::Event => "openfda-event",
            Self::Label => "openfda-label",
            Self::DrugsFda => "openfda-drugsfda",
            Self::FiveTenK => "openfda-510k",
            Self::Ndc => "openfda-ndc",
        }
    }

    /// Corresponding [`SafetyCategory`] for records returned by this endpoint.
    #[must_use]
    pub const fn category(self) -> SafetyCategory {
        match self {
            Self::Event => SafetyCategory::DrugRecall,
            Self::Label => SafetyCategory::DrugLabel,
            Self::DrugsFda => SafetyCategory::DrugLabel,
            Self::FiveTenK => SafetyCategory::DeviceRecall,
            Self::Ndc => SafetyCategory::RxNorm,
        }
    }

    /// Parses an endpoint slug (`event`, `label`, `drugsfda`, `510k`, `ndc`).
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        match input.trim().to_ascii_lowercase().as_str() {
            "event" | "events" | "faers" | "adverse" => Some(Self::Event),
            "label" | "labels" | "spl" => Some(Self::Label),
            "drugsfda" | "approvals" | "nda" | "anda" => Some(Self::DrugsFda),
            "510k" | "five_ten_k" | "device-510k" => Some(Self::FiveTenK),
            "ndc" => Some(Self::Ndc),
            _ => None,
        }
    }
}

/// Returns the optional `FDA_API_KEY` from the environment.
#[must_use]
pub fn fda_api_key() -> Option<String> {
    std::env::var("FDA_API_KEY")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Builds a [`bs_core::HostRateLimiter`] for openFDA (conservative keyless limit; higher with `FDA_API_KEY`).
#[must_use]
pub fn openfda_rate_limiter(has_api_key: bool) -> bs_core::HostRateLimiter {
    if has_api_key {
        bs_core::HostRateLimiter::new(4.0, 4.0)
    } else {
        bs_core::HostRateLimiter::new(2.0, 1.0)
    }
}

/// Builds an openFDA URL for one of the structured endpoints (`event`, `label`, `drugsfda`, `510k`, `ndc`),
/// optionally appending `api_key` when `FDA_API_KEY` is configured.
#[must_use]
pub fn build_openfda_endpoint_url(endpoint: OpenFdaEndpoint, query: &str, limit: usize) -> String {
    build_openfda_endpoint_url_with_key(endpoint, query, limit, fda_api_key().as_deref())
}

/// Deterministic helper accepting an explicit optional `api_key`.
#[must_use]
pub fn build_openfda_endpoint_url_with_key(
    endpoint: OpenFdaEndpoint,
    query: &str,
    limit: usize,
    api_key: Option<&str>,
) -> String {
    let clamped = limit.clamp(1, MAX_SAFETY_LIMIT);
    let safe_query = quote_openfda_query(query);
    let key_param = api_key
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .map(|k| format!("&api_key={}", encode_param(k)))
        .unwrap_or_default();
    format!(
        "{OPENFDA_BASE_URL}/{}?search={}&limit={clamped}{key_param}",
        endpoint.path(),
        encode_param(&safe_query)
    )
}

/// Parses an openFDA JSON payload for `event`, `label`, `drugsfda`, `510k`, or `ndc`.
pub fn parse_openfda_endpoint_json(
    json: &str,
    endpoint: OpenFdaEndpoint,
    limit: usize,
) -> SocialResult<Vec<SafetyRecord>> {
    let source = endpoint.source_name();
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: source.to_string(),
        detail: e.to_string(),
    })?;
    let results = val
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let first_str = |arr: Option<&Value>| -> Option<String> {
        arr.and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .map(|s| normalize_mojibake(s.trim()))
            .filter(|s| !s.is_empty())
    };

    let mut out = Vec::new();
    for item in results.iter().take(limit.clamp(1, MAX_SAFETY_LIMIT)) {
        let record = match endpoint {
            OpenFdaEndpoint::Event => {
                let reactions: Vec<String> = item
                    .pointer("/patient/reaction")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(|r| r.get("reactionmeddrapt").and_then(Value::as_str))
                            .take(5)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default();
                let drug = item
                    .pointer("/patient/drug/0/medicinalproduct")
                    .and_then(Value::as_str)
                    .unwrap_or("Unknown drug");
                let serious = item
                    .get("serious")
                    .and_then(Value::as_str)
                    .map(|s| if s == "1" { "serious" } else { "non-serious" }.to_string());
                SafetyRecord {
                    source: source.to_string(),
                    category: endpoint.category(),
                    title: normalize_mojibake(&truncate_chars(drug, 140)),
                    identifier: item
                        .get("safetyreportid")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    url: Some("https://open.fda.gov/apis/drug/event/".to_string()),
                    status_or_severity: serious,
                    published: item
                        .get("receiptdate")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    summary: truncate_chars(&reactions.join(", "), 400),
                    firm_or_company: item
                        .pointer("/primarysource/reportercountry")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                }
            }
            OpenFdaEndpoint::Label => {
                let title = first_str(item.pointer("/openfda/brand_name"))
                    .or_else(|| first_str(item.pointer("/openfda/generic_name")))
                    .unwrap_or_else(|| "FDA Drug Label".to_string());
                let summary = first_str(item.get("indications_and_usage"))
                    .or_else(|| first_str(item.get("warnings")))
                    .or_else(|| first_str(item.get("description")))
                    .unwrap_or_default();
                SafetyRecord {
                    source: source.to_string(),
                    category: endpoint.category(),
                    title: truncate_chars(&title, 140),
                    identifier: item
                        .get("set_id")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    url: Some("https://open.fda.gov/apis/drug/label/".to_string()),
                    status_or_severity: first_str(item.pointer("/openfda/route")),
                    published: item
                        .get("effective_time")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    summary: truncate_chars(&summary, 400),
                    firm_or_company: first_str(item.pointer("/openfda/manufacturer_name")),
                }
            }
            OpenFdaEndpoint::DrugsFda => {
                let app_no = item
                    .get("application_number")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let brand = item
                    .pointer("/products/0/brand_name")
                    .and_then(Value::as_str)
                    .or(app_no.as_deref())
                    .unwrap_or("Drugs@FDA Record");
                let status = item
                    .pointer("/products/0/marketing_status")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let dosage = item
                    .pointer("/products/0/dosage_form")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let route = item
                    .pointer("/products/0/route")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let summary = [dosage, route]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" | ");
                SafetyRecord {
                    source: source.to_string(),
                    category: endpoint.category(),
                    title: normalize_mojibake(&truncate_chars(brand, 140)),
                    identifier: app_no,
                    url: Some("https://www.accessdata.fda.gov/scripts/cder/daf/".to_string()),
                    status_or_severity: status,
                    published: item
                        .pointer("/submissions/0/submission_status_date")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    summary: truncate_chars(&summary, 400),
                    firm_or_company: item
                        .get("sponsor_name")
                        .and_then(Value::as_str)
                        .map(normalize_mojibake),
                }
            }
            OpenFdaEndpoint::FiveTenK => {
                let k_num = item
                    .get("k_number")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let device = item
                    .get("device_name")
                    .and_then(Value::as_str)
                    .unwrap_or("510(k) Device");
                SafetyRecord {
                    source: source.to_string(),
                    category: endpoint.category(),
                    title: normalize_mojibake(&truncate_chars(device, 140)),
                    identifier: k_num.clone(),
                    url: k_num.map(|k| {
                        format!(
                            "https://www.accessdata.fda.gov/scripts/cdrh/cfdocs/cfpmn/pmn.cfm?ID={k}"
                        )
                    }),
                    status_or_severity: item
                        .get("decision_code")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    published: item
                        .get("decision_date")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    summary: item
                        .get("decision_description")
                        .and_then(Value::as_str)
                        .map(|s| normalize_mojibake(&truncate_chars(s, 400)))
                        .unwrap_or_default(),
                    firm_or_company: item
                        .get("applicant")
                        .and_then(Value::as_str)
                        .map(normalize_mojibake),
                }
            }
            OpenFdaEndpoint::Ndc => {
                let ndc = item
                    .get("product_ndc")
                    .and_then(Value::as_str)
                    .map(str::to_string);
                let title = item
                    .get("brand_name")
                    .or_else(|| item.get("generic_name"))
                    .and_then(Value::as_str)
                    .unwrap_or("NDC Product");
                let generic = item
                    .get("generic_name")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let dosage = item
                    .get("dosage_form")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let summary = [generic, dosage]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" | ");
                SafetyRecord {
                    source: source.to_string(),
                    category: endpoint.category(),
                    title: normalize_mojibake(&truncate_chars(title, 140)),
                    identifier: ndc,
                    url: Some("https://open.fda.gov/apis/drug/ndc/".to_string()),
                    status_or_severity: item
                        .get("marketing_category")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    published: item
                        .get("listing_expiration_date")
                        .and_then(Value::as_str)
                        .map(str::to_string),
                    summary: truncate_chars(&summary, 400),
                    firm_or_company: item
                        .get("labeler_name")
                        .and_then(Value::as_str)
                        .map(normalize_mojibake),
                }
            }
        };
        out.push(record);
    }
    Ok(out)
}

/// Fetches a structured openFDA endpoint (`event`, `label`, `drugsfda`, `510k`, `ndc`),
/// treating HTTP 404 / `NOT_FOUND` responses as an empty result without warning.
pub async fn fetch_openfda_endpoint(
    fetcher: &dyn Fetcher,
    endpoint: OpenFdaEndpoint,
    query: &str,
    limit: usize,
) -> (Vec<SafetyRecord>, Option<PlatformDiagnostic>) {
    let source = endpoint.source_name();
    let url = build_openfda_endpoint_url(endpoint, query, limit);
    match fetcher.fetch(api_get(url)).await {
        Ok(resp) if resp.status == 404 => {
            let body = String::from_utf8_lossy(&resp.body);
            if body.is_empty()
                || body.contains("NOT_FOUND")
                || body.to_ascii_lowercase().contains("no matches found")
            {
                return (Vec::new(), None);
            }
            (
                Vec::new(),
                Some(PlatformDiagnostic::SourceError {
                    platform: source.to_string(),
                    detail: format!("HTTP 404 from {source}"),
                }),
            )
        }
        Ok(resp) => match crate::util::check_status(&resp, source) {
            Ok(()) => {
                let body = String::from_utf8_lossy(&resp.body);
                match parse_openfda_endpoint_json(&body, endpoint, limit) {
                    Ok(v) => (v, None),
                    Err(e) => (
                        Vec::new(),
                        Some(PlatformDiagnostic::SchemaChanged {
                            platform: source.to_string(),
                            detail: e.to_string(),
                        }),
                    ),
                }
            }
            Err(e) => (
                Vec::new(),
                Some(PlatformDiagnostic::SourceError {
                    platform: source.to_string(),
                    detail: e.to_string(),
                }),
            ),
        },
        Err(bs_core::BeastError::HttpStatus(404)) => (Vec::new(), None),
        Err(e) => (
            Vec::new(),
            Some(PlatformDiagnostic::SourceError {
                platform: source.to_string(),
                detail: e.to_string(),
            }),
        ),
    }
}

async fn fetch_openfda_enforcement(
    fetcher: &dyn Fetcher,
    endpoint: &str,
    query: &str,
    category: SafetyCategory,
    limit: usize,
) -> (Vec<SafetyRecord>, Option<PlatformDiagnostic>) {
    let source = match category {
        SafetyCategory::FoodRecall => "openfda-food",
        SafetyCategory::DeviceRecall => "openfda-device",
        _ => "openfda-drug",
    };
    let url = build_openfda_enforcement_url(endpoint, query, limit);
    match fetcher.fetch(api_get(url)).await {
        Ok(resp) if resp.status == 404 => {
            let body = String::from_utf8_lossy(&resp.body);
            if body.is_empty()
                || body.contains("NOT_FOUND")
                || body.to_ascii_lowercase().contains("no matches found")
            {
                return (Vec::new(), None);
            }
            (
                Vec::new(),
                Some(PlatformDiagnostic::SourceError {
                    platform: source.to_string(),
                    detail: format!("HTTP 404 from {source}"),
                }),
            )
        }
        Ok(resp) => match crate::util::check_status(&resp, source) {
            Ok(()) => {
                let body = String::from_utf8_lossy(&resp.body);
                match parse_openfda_enforcement_json(&body, category, limit) {
                    Ok(v) => (v, None),
                    Err(e) => (
                        Vec::new(),
                        Some(PlatformDiagnostic::SchemaChanged {
                            platform: source.to_string(),
                            detail: e.to_string(),
                        }),
                    ),
                }
            }
            Err(e) => (
                Vec::new(),
                Some(PlatformDiagnostic::SourceError {
                    platform: source.to_string(),
                    detail: e.to_string(),
                }),
            ),
        },
        Err(bs_core::BeastError::HttpStatus(404)) => (Vec::new(), None),
        Err(e) => (
            Vec::new(),
            Some(PlatformDiagnostic::SourceError {
                platform: source.to_string(),
                detail: e.to_string(),
            }),
        ),
    }
}

/// Normalizes common UTF-8/Latin-1 mojibake sequences in upstream safety text fields.
#[must_use]
pub fn normalize_mojibake(input: &str) -> String {
    if !input.contains(['\u{00C2}', '\u{00E2}', '\u{00BF}']) {
        return input.to_string();
    }
    input
        .replace("\u{00C2}\u{00BF}", "")
        .replace('\u{00BF}', "")
        .replace("\u{00C2}\u{00A9}", "©")
        .replace("\u{00C2}\u{00AE}", "®")
        .replace("\u{00C2}\u{00B0}", "°")
        .replace("\u{00C2}\u{00A0}", " ")
        .replace("\u{00E2}\u{20AC}\u{2122}", "'")
        .replace("\u{00E2}\u{20AC}\u{0153}", "\"")
        .replace("\u{00E2}\u{20AC}\u{009D}", "\"")
        .replace("\u{00E2}\u{20AC}\u{201C}", "-")
        .replace("\u{00E2}\u{20AC}\u{201D}", "-")
        .replace("\u{00E2}\u{20AC}\u{00A6}", "...")
        .replace("\u{00C2}", "")
}

/// Returns `true` when `query` looks like a bare vehicle make (e.g. `"toyota"`, `"honda"`, `"ford"`).
#[must_use]
pub fn is_bare_vehicle_make(query: &str) -> bool {
    let norm = query.trim().to_ascii_lowercase();
    matches!(
        norm.as_str(),
        "toyota"
            | "honda"
            | "ford"
            | "chevrolet"
            | "chevy"
            | "nissan"
            | "bmw"
            | "mercedes"
            | "mercedes-benz"
            | "audi"
            | "volkswagen"
            | "vw"
            | "hyundai"
            | "kia"
            | "subaru"
            | "mazda"
            | "lexus"
            | "acura"
            | "infiniti"
            | "jeep"
            | "dodge"
            | "ram"
            | "chrysler"
            | "gmc"
            | "buick"
            | "cadillac"
            | "tesla"
            | "rivian"
            | "lucid"
            | "volvo"
            | "porsche"
            | "jaguar"
            | "mitsubishi"
            | "suzuki"
    )
}

/// Parses an openFDA enforcement JSON response.
pub fn parse_openfda_enforcement_json(
    json: &str,
    category: SafetyCategory,
    limit: usize,
) -> SocialResult<Vec<SafetyRecord>> {
    let source = match category {
        SafetyCategory::FoodRecall => "openfda-food",
        SafetyCategory::DeviceRecall => "openfda-device",
        _ => "openfda-drug",
    };
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: source.to_string(),
        detail: e.to_string(),
    })?;
    let results = val
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for item in results.iter().take(limit.clamp(1, MAX_SAFETY_LIMIT)) {
        let title = item
            .get("product_description")
            .and_then(Value::as_str)
            .map(|s| normalize_mojibake(&truncate_chars(s.trim(), 140)))
            .unwrap_or_default();
        if title.is_empty() {
            continue;
        }
        out.push(SafetyRecord {
            source: source.to_string(),
            category,
            title,
            identifier: item
                .get("recall_number")
                .and_then(Value::as_str)
                .map(str::to_string),
            url: Some("https://www.accessdata.fda.gov/scripts/ires/index.cfm".to_string()),
            status_or_severity: item
                .get("classification")
                .and_then(Value::as_str)
                .map(str::to_string),
            published: item
                .get("report_date")
                .and_then(Value::as_str)
                .map(str::to_string),
            summary: item
                .get("reason_for_recall")
                .and_then(Value::as_str)
                .map(|s| normalize_mojibake(&truncate_chars(s.trim(), 400)))
                .unwrap_or_default(),
            firm_or_company: item
                .get("recalling_firm")
                .and_then(Value::as_str)
                .map(normalize_mojibake),
        });
    }
    Ok(out)
}

/// Builds the official DailyMed v2 SPL search URL.
#[must_use]
pub fn build_dailymed_spl_url(drug_name: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_SAFETY_LIMIT);
    format!(
        "{DAILYMED_SPLS_URL}?drug_name={}&pagesize={clamped}",
        encode_param(drug_name)
    )
}

/// Parses a DailyMed v2 SPL JSON response.
pub fn parse_dailymed_spl_json(json: &str, limit: usize) -> SocialResult<Vec<SafetyRecord>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "dailymed".to_string(),
        detail: e.to_string(),
    })?;
    let rows = val
        .get("data")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for item in rows.iter().take(limit.clamp(1, MAX_SAFETY_LIMIT)) {
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let setid = item
            .get("setid")
            .and_then(Value::as_str)
            .map(str::to_string);
        let url = setid
            .as_deref()
            .map(|id| format!("https://dailymed.nlm.nih.gov/dailymed/drugInfo.cfm?setid={id}"));
        out.push(SafetyRecord {
            source: "dailymed".to_string(),
            category: SafetyCategory::DrugLabel,
            title,
            identifier: setid,
            url,
            status_or_severity: item.get("spl_version").map(|v| format!("v{v}")),
            published: item
                .get("published_date")
                .and_then(Value::as_str)
                .map(str::to_string),
            summary: String::new(),
            firm_or_company: None,
        });
    }
    Ok(out)
}

/// Builds the official NLM RxNorm drug lookup URL.
#[must_use]
pub fn build_rxnorm_drugs_url(name: &str) -> String {
    format!("{RXNORM_DRUGS_URL}?name={}", encode_param(name))
}

/// Parses an NLM RxNorm `/REST/drugs.json` response.
pub fn parse_rxnorm_drugs_json(json: &str, limit: usize) -> SocialResult<Vec<SafetyRecord>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "rxnorm".to_string(),
        detail: e.to_string(),
    })?;
    let groups = val
        .get("drugGroup")
        .and_then(|g| g.get("conceptGroup"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    let max = limit.clamp(1, MAX_SAFETY_LIMIT);
    for group in groups {
        let tty = group.get("tty").and_then(Value::as_str).map(str::to_string);
        let props = group
            .get("conceptProperties")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for p in props {
            if out.len() >= max {
                return Ok(out);
            }
            let title = p
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .trim()
                .to_string();
            if title.is_empty() {
                continue;
            }
            let rxcui = p.get("rxcui").and_then(Value::as_str).map(str::to_string);
            let summary = p
                .get("synonym")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            out.push(SafetyRecord {
                source: "rxnorm".to_string(),
                category: SafetyCategory::RxNorm,
                title,
                identifier: rxcui.clone(),
                url: rxcui.as_deref().map(|id| {
                    format!("https://mor.nlm.nih.gov/RxNav/search?searchBy=RXCUI&searchTerm={id}")
                }),
                status_or_severity: tty.clone(),
                published: None,
                summary,
                firm_or_company: None,
            });
        }
    }
    Ok(out)
}

/// Builds the official US CPSC SaferProducts Recall REST API URL.
#[must_use]
pub fn build_cpsc_recall_url(query: &str) -> String {
    format!(
        "{CPSC_RECALLS_URL}?format=json&ProductName={}",
        encode_param(query)
    )
}

/// Returns `true` when a response body from a JSON endpoint begins with HTML markup
/// (e.g. a cached HTTP `200 OK` error, challenge, or maintenance page).
fn looks_like_html_body(body: &str) -> bool {
    let trimmed = body.trim_start_matches('\u{feff}').trim_start();
    let prefix: String = trimmed.chars().take(64).collect();
    let lower = prefix.to_ascii_lowercase();
    lower.starts_with("<!doctype html")
        || lower.starts_with("<html")
        || lower.starts_with("<head")
        || lower.starts_with("<body")
        || lower.starts_with("<title")
        || lower.starts_with("<div")
        || lower.starts_with("<script")
        || lower.starts_with("<!--")
}

/// Guards JSON-claiming safety endpoints (`cpsc`, `nhtsa`) against cached HTTP `200 OK`
/// HTML error, challenge, or maintenance pages before attempting JSON deserialization.
fn reject_html_for_json_api(body: &str, source_name: &str) -> SocialResult<()> {
    if !looks_like_html_body(body) {
        return Ok(());
    }
    let lower = body.to_ascii_lowercase();
    let kind = if lower.contains("cloudflare")
        || lower.contains("captcha")
        || lower.contains("challenge")
        || lower.contains("just a moment")
    {
        "challenge/bot-protection"
    } else if lower.contains("maintenance")
        || lower.contains("temporarily unavailable")
        || lower.contains("service unavailable")
    {
        "maintenance"
    } else {
        "error/interstitial"
    };
    Err(SocialError::SchemaChanged {
        platform: source_name.to_string(),
        detail: format!(
            "expected JSON but received HTML {kind} page (possible cached HTTP 200 OK error or WAF response)"
        ),
    })
}

/// Parses a US CPSC SaferProducts Recall JSON array.
pub fn parse_cpsc_recall_json(json: &str, limit: usize) -> SocialResult<Vec<SafetyRecord>> {
    reject_html_for_json_api(json, "cpsc")?;
    let arr: Vec<Value> = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "cpsc".to_string(),
        detail: e.to_string(),
    })?;
    let mut out = Vec::new();
    for item in arr.iter().take(limit.clamp(1, MAX_SAFETY_LIMIT)) {
        let title = item
            .get("Title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let firm = item
            .get("Manufacturers")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(|m| m.get("Name"))
            .and_then(Value::as_str)
            .map(str::to_string);
        out.push(SafetyRecord {
            source: "cpsc".to_string(),
            category: SafetyCategory::ProductRecall,
            title,
            identifier: item
                .get("RecallNumber")
                .and_then(Value::as_str)
                .map(str::to_string),
            url: item.get("URL").and_then(Value::as_str).map(str::to_string),
            status_or_severity: item
                .get("Hazards")
                .and_then(Value::as_array)
                .and_then(|a| a.first())
                .and_then(|h| h.get("Name"))
                .and_then(Value::as_str)
                .map(str::to_string),
            published: item
                .get("RecallDate")
                .and_then(Value::as_str)
                .map(str::to_string),
            summary: item
                .get("Description")
                .and_then(Value::as_str)
                .map(|s| truncate_chars(s.trim(), 400))
                .unwrap_or_default(),
            firm_or_company: firm,
        });
    }
    Ok(out)
}

/// Builds the official US NHTSA recallsByVehicle URL.
#[must_use]
pub fn build_nhtsa_recalls_url(make: &str, model: &str, model_year: u16) -> String {
    format!(
        "{NHTSA_RECALLS_URL}?make={}&model={}&modelYear={model_year}",
        encode_param(make),
        encode_param(model)
    )
}

/// Parses a US NHTSA recalls JSON response.
pub fn parse_nhtsa_recalls_json(json: &str, limit: usize) -> SocialResult<Vec<SafetyRecord>> {
    reject_html_for_json_api(json, "nhtsa")?;
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "nhtsa".to_string(),
        detail: e.to_string(),
    })?;
    let rows = val
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for item in rows.iter().take(limit.clamp(1, MAX_SAFETY_LIMIT)) {
        let component = item
            .get("Component")
            .and_then(Value::as_str)
            .unwrap_or("Vehicle recall")
            .trim()
            .to_string();
        let campaign = item
            .get("NHTSACampaignNumber")
            .and_then(Value::as_str)
            .map(str::to_string);
        let url = campaign
            .as_deref()
            .map(|c| format!("https://www.nhtsa.gov/recalls?nhtsaId={c}"));
        out.push(SafetyRecord {
            source: "nhtsa".to_string(),
            category: SafetyCategory::VehicleRecall,
            title: component,
            identifier: campaign,
            url,
            status_or_severity: None,
            published: item
                .get("ReportReceivedDate")
                .and_then(Value::as_str)
                .map(str::to_string),
            summary: item
                .get("Summary")
                .and_then(Value::as_str)
                .map(|s| truncate_chars(s.trim(), 400))
                .unwrap_or_default(),
            firm_or_company: item
                .get("Manufacturer")
                .and_then(Value::as_str)
                .map(str::to_string),
        });
    }
    Ok(out)
}

/// Builds the official US CFPB consumer complaints search JSON URL.
#[must_use]
pub fn build_cfpb_complaints_url(query: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_SAFETY_LIMIT);
    format!(
        "{CFPB_COMPLAINTS_URL}?search_term={}&size={clamped}",
        encode_param(query)
    )
}

/// Parses a US CFPB Elasticsearch hits JSON response.
pub fn parse_cfpb_complaints_json(json: &str, limit: usize) -> SocialResult<Vec<SafetyRecord>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "cfpb".to_string(),
        detail: e.to_string(),
    })?;
    let hits = val
        .get("hits")
        .and_then(|h| h.get("hits"))
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for hit in hits.iter().take(limit.clamp(1, MAX_SAFETY_LIMIT)) {
        let Some(src) = hit.get("_source") else {
            continue;
        };
        let product = src
            .get("product")
            .and_then(Value::as_str)
            .unwrap_or("Financial product");
        let issue = src
            .get("issue")
            .and_then(Value::as_str)
            .unwrap_or("Complaint");
        let title = format!("{product} — {issue}");
        let id = src
            .get("complaint_id")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                src.get("complaint_id")
                    .and_then(Value::as_i64)
                    .map(|n| n.to_string())
            });
        let summary = src
            .get("complaint_what_happened")
            .and_then(Value::as_str)
            .map(|s| truncate_chars(s.trim(), 400))
            .unwrap_or_default();
        out.push(SafetyRecord {
            source: "cfpb".to_string(),
            category: SafetyCategory::FinancialComplaint,
            title,
            identifier: id,
            url: Some(
                "https://www.consumerfinance.gov/data-research/consumer-complaints/".to_string(),
            ),
            status_or_severity: src
                .get("company_response")
                .and_then(Value::as_str)
                .map(str::to_string),
            published: src
                .get("date_received")
                .and_then(Value::as_str)
                .map(str::to_string),
            summary,
            firm_or_company: src
                .get("company")
                .and_then(Value::as_str)
                .map(str::to_string),
        });
    }
    Ok(out)
}

/// Builds the official US Medicaid NADAC datastore query URL.
#[must_use]
pub fn build_nadac_url(query: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_SAFETY_LIMIT);
    format!(
        "{MEDICAID_NADAC_URL}?conditions[0][property]=ndc_description&conditions[0][value]={}&conditions[0][operator]=contains&limit={clamped}",
        encode_param(query)
    )
}

/// Parses a US Medicaid NADAC JSON response.
pub fn parse_nadac_json(json: &str, limit: usize) -> SocialResult<Vec<SafetyRecord>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "medicaid-nadac".to_string(),
        detail: e.to_string(),
    })?;
    let rows = val
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for item in rows.iter().take(limit.clamp(1, MAX_SAFETY_LIMIT)) {
        let title = item
            .get("ndc_description")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let per_unit = item.get("nadac_per_unit").and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_f64().map(|n| format!("{n:.4}")))
        });
        let pricing_unit = item
            .get("pricing_unit")
            .and_then(Value::as_str)
            .unwrap_or("unit");
        let status = per_unit.map(|p| format!("${p}/{pricing_unit}"));
        out.push(SafetyRecord {
            source: "medicaid-nadac".to_string(),
            category: SafetyCategory::DrugPricing,
            title,
            identifier: item.get("ndc").and_then(Value::as_str).map(str::to_string),
            url: Some("https://data.medicaid.gov/".to_string()),
            status_or_severity: status,
            published: item
                .get("effective_date")
                .and_then(Value::as_str)
                .map(str::to_string),
            summary: item
                .get("classification_for_rate_setting")
                .and_then(Value::as_str)
                .map(|c| format!("Rate class: {c}"))
                .unwrap_or_default(),
            firm_or_company: None,
        });
    }
    Ok(out)
}

/// Builds the official Open Food Facts v2 product JSON URL for a barcode.
#[must_use]
pub fn build_open_food_facts_product_url(barcode: &str) -> String {
    let clean: String = barcode
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .collect();
    format!("{OPEN_FOOD_FACTS_PRODUCT_URL}/{clean}.json")
}

/// Builds the official Open Food Facts text search JSON URL for a product name.
#[must_use]
pub fn build_open_food_facts_search_url(query: &str) -> String {
    let encoded = encode_param(query.trim());
    format!(
        "https://world.openfoodfacts.org/cgi/search.pl?search_terms={encoded}&json=1&page_size=1"
    )
}

/// Extracts the top product from an Open Food Facts search response as a v2-like JSON payload.
pub fn extract_open_food_facts_top_product_score(json: &str) -> SocialResult<FoodSafetyScore> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "open-food-facts".to_string(),
        detail: e.to_string(),
    })?;
    let first = val
        .get("products")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .ok_or_else(|| SocialError::Parse {
            source_name: "open-food-facts".to_string(),
            detail: "no matching products found in Open Food Facts search".to_string(),
        })?;
    let wrapped = serde_json::json!({
        "status": 1,
        "code": first.get("code").and_then(Value::as_str).unwrap_or(""),
        "product": first,
    });
    parse_open_food_facts_score(&wrapped.to_string())
}

/// Parses an Open Food Facts v2 product JSON payload and computes its Yuka-style score.
pub fn parse_open_food_facts_score(json: &str) -> SocialResult<FoodSafetyScore> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "open-food-facts".to_string(),
        detail: e.to_string(),
    })?;
    let status = val.get("status").and_then(Value::as_i64).unwrap_or(0);
    if status != 1 {
        return Err(SocialError::Parse {
            source_name: "open-food-facts".to_string(),
            detail: "product not found in Open Food Facts".to_string(),
        });
    }
    let prod = val.get("product").ok_or_else(|| SocialError::Parse {
        source_name: "open-food-facts".to_string(),
        detail: "missing product object".to_string(),
    })?;
    let barcode = val
        .get("code")
        .and_then(Value::as_str)
        .or_else(|| prod.get("code").and_then(Value::as_str))
        .unwrap_or_default()
        .to_string();
    let product_name = prod
        .get("product_name")
        .and_then(Value::as_str)
        .unwrap_or("Unknown product")
        .trim()
        .to_string();
    let brands = prod
        .get("brands")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let nutriscore_grade = prod
        .get("nutriscore_grade")
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| matches!(s.as_str(), "a" | "b" | "c" | "d" | "e"));
    let nova_group = prod
        .get("nova_group")
        .and_then(Value::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .filter(|n| (1..=4).contains(n));
    let additives_count = prod
        .get("additives_tags")
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0);
    let is_organic = prod
        .get("labels_tags")
        .and_then(Value::as_array)
        .is_some_and(|tags| {
            tags.iter().any(|t| {
                t.as_str()
                    .is_some_and(|s| s.to_ascii_lowercase().contains("organic"))
            })
        });
    let breakdown = calculate_yuka_score(
        nutriscore_grade.as_deref(),
        nova_group,
        additives_count,
        is_organic,
    );
    let grade = yuka_grade(breakdown.score).to_string();
    Ok(FoodSafetyScore {
        barcode,
        product_name,
        brands,
        nutriscore_grade,
        nova_group,
        additives_count,
        is_organic,
        score: breakdown.score,
        grade,
        breakdown,
    })
}

/// Builds the official Health Canada Recalls & Safety Alerts JSON search URL.
#[must_use]
pub fn build_health_canada_recalls_url(query: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_SAFETY_LIMIT);
    format!(
        "{HEALTH_CANADA_RECALLS_URL}?search={}&lang=en&lim={clamped}&off=0",
        encode_param(query)
    )
}

/// Parses a Health Canada Recalls & Safety Alerts JSON response.
pub fn parse_health_canada_json(
    json: &str,
    query_filter: Option<&str>,
    limit: usize,
) -> SocialResult<Vec<SafetyRecord>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "health-canada".to_string(),
        detail: e.to_string(),
    })?;
    let rows = val
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let needle = query_filter
        .map(|q| q.trim().to_ascii_lowercase())
        .filter(|q| !q.is_empty());
    let mut out = Vec::new();
    for item in rows {
        if out.len() >= limit.clamp(1, MAX_SAFETY_LIMIT) {
            break;
        }
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let category_label = item
            .get("category")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .map(str::to_string);
        if let Some(ref q) = needle {
            let hay = title.to_ascii_lowercase();
            let cat_hay = category_label
                .as_deref()
                .unwrap_or_default()
                .to_ascii_lowercase();
            if !hay.contains(q) && !cat_hay.contains(q) {
                continue;
            }
        }
        let id = item
            .get("recallId")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                item.get("recallId")
                    .and_then(Value::as_i64)
                    .map(|n| n.to_string())
            });
        let url = item.get("url").and_then(Value::as_str).map(|u| {
            if u.starts_with("http") {
                u.to_string()
            } else {
                format!("https://healthycanadians.gc.ca{u}")
            }
        });
        let published = item
            .get("date_published")
            .and_then(Value::as_i64)
            .map(|ts| ts.to_string())
            .or_else(|| {
                item.get("date_published")
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
        let mapped_cat = match category_label.as_deref().unwrap_or_default() {
            "2" | "food" | "Food" => SafetyCategory::FoodRecall,
            "3" | "vehicle" | "Vehicles" => SafetyCategory::VehicleRecall,
            "4" | "health" | "Health products" => SafetyCategory::DrugRecall,
            _ => SafetyCategory::ProductRecall,
        };
        out.push(SafetyRecord {
            source: "health-canada".to_string(),
            category: mapped_cat,
            title: truncate_chars(&title, 180),
            identifier: id,
            url,
            status_or_severity: category_label,
            published,
            summary: item
                .get("summary")
                .and_then(Value::as_str)
                .map(|s| truncate_chars(s.trim(), 400))
                .unwrap_or_default(),
            firm_or_company: None,
        });
    }
    Ok(out)
}

/// Builds the official UK Food Standards Agency (FSA) food alerts JSON URL.
#[must_use]
pub fn build_uk_fsa_alerts_url(query: &str, limit: usize) -> String {
    let clamped = limit.clamp(1, MAX_SAFETY_LIMIT);
    format!(
        "{UK_FSA_ALERTS_URL}?search={}&_limit={clamped}",
        encode_param(query)
    )
}

/// Parses a UK Food Standards Agency (FSA) `/food-alerts/id` JSON response.
pub fn parse_uk_fsa_alerts_json(
    json: &str,
    query_filter: Option<&str>,
    limit: usize,
) -> SocialResult<Vec<SafetyRecord>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "uk-fsa".to_string(),
        detail: e.to_string(),
    })?;
    let rows = val
        .get("items")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let needle = query_filter
        .map(|q| q.trim().to_ascii_lowercase())
        .filter(|q| !q.is_empty());
    let mut out = Vec::new();
    for item in rows {
        if out.len() >= limit.clamp(1, MAX_SAFETY_LIMIT) {
            break;
        }
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .or_else(|| item.get("shortTitle").and_then(Value::as_str))
            .unwrap_or_default()
            .trim()
            .to_string();
        if title.is_empty() {
            continue;
        }
        let problem = item
            .get("problem")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(|p| p.get("riskStatement"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .trim()
            .to_string();
        if let Some(ref q) = needle
            && !title.to_ascii_lowercase().contains(q)
            && !problem.to_ascii_lowercase().contains(q)
        {
            continue;
        }
        let id = item
            .get("notation")
            .and_then(Value::as_str)
            .map(str::to_string);
        let url = item
            .get("alertURL")
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| item.get("@id").and_then(Value::as_str).map(str::to_string));
        let status = item
            .get("status")
            .and_then(|s| s.get("label"))
            .and_then(Value::as_str)
            .map(str::to_string)
            .or_else(|| {
                item.get("type")
                    .and_then(Value::as_array)
                    .and_then(|a| a.first())
                    .and_then(Value::as_str)
                    .map(str::to_string)
            });
        let published = item
            .get("created")
            .and_then(Value::as_str)
            .map(str::to_string);
        let summary = if !problem.is_empty() {
            truncate_chars(&problem, 400)
        } else {
            item.get("actionTaken")
                .and_then(Value::as_str)
                .map(|s| truncate_chars(s.trim(), 400))
                .unwrap_or_default()
        };
        out.push(SafetyRecord {
            source: "uk-fsa".to_string(),
            category: SafetyCategory::FoodRecall,
            title,
            identifier: id,
            url,
            status_or_severity: status,
            published,
            summary,
            firm_or_company: None,
        });
    }
    Ok(out)
}

/// Parses a generic Atom or RSS safety alert feed into normalized [`SafetyRecord`] entries.
///
/// Used for EU, UK MHRA, Asia, Oceania, Africa, and WHO feeds.
#[must_use]
pub fn parse_safety_feed_xml(
    xml: &str,
    source_name: &str,
    category: SafetyCategory,
    query_filter: Option<&str>,
    limit: usize,
) -> Vec<SafetyRecord> {
    let needle = query_filter
        .map(|q| q.trim().to_ascii_lowercase())
        .filter(|q| !q.is_empty());
    crate::news_feeds::parse_feed_entries_rs(xml, source_name)
        .unwrap_or_default()
        .into_iter()
        .filter(|entry| {
            let Some(ref q) = needle else { return true };
            entry.title.to_ascii_lowercase().contains(q)
                || entry.summary.to_ascii_lowercase().contains(q)
        })
        .take(limit.clamp(1, MAX_SAFETY_LIMIT))
        .map(|entry| SafetyRecord {
            source: source_name.to_string(),
            category,
            title: truncate_chars(&entry.title, 180),
            identifier: None,
            url: if entry.url.is_empty() {
                None
            } else {
                Some(entry.url)
            },
            status_or_severity: None,
            published: entry.published,
            summary: truncate_chars(&entry.summary, 400),
            firm_or_company: entry.author,
        })
        .collect()
}

fn select_safety_feed_sources(
    norm_country: Option<&str>,
    region: Option<SafetyRegion>,
) -> Vec<SafetySourceEntry> {
    SAFETY_SOURCE_REGISTRY
        .iter()
        .copied()
        .filter(|entry| matches!(entry.format, "rss" | "atom"))
        .filter(|entry| {
            if let Some(cc) = norm_country {
                if cc == "NZ" {
                    entry.country.eq_ignore_ascii_case("NZ") || entry.id == "au-fsanz-recalls"
                } else {
                    entry.country.eq_ignore_ascii_case(cc)
                }
            } else if let Some(r) = region {
                entry.region == r
            } else {
                false
            }
        })
        .collect()
}

fn looks_like_feed_xml(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    lower.contains("<rss")
        || lower.contains("<feed")
        || lower.contains("<item")
        || lower.contains("<entry")
        || lower.contains("<rdf")
}

async fn fetch_safety_feeds(
    fetcher: &dyn Fetcher,
    sources: &[SafetySourceEntry],
    query_filter: Option<&str>,
    limit: usize,
    items: &mut Vec<SafetyRecord>,
    warnings: &mut Vec<PlatformDiagnostic>,
) {
    for entry in sources {
        if items.len() >= limit {
            break;
        }
        let remaining = limit - items.len();
        match fetch_text(fetcher, api_get(entry.url), entry.id).await {
            Ok(body) => {
                if !looks_like_feed_xml(&body) {
                    warnings.push(PlatformDiagnostic::SchemaChanged {
                        platform: entry.id.to_string(),
                        detail: "response is not a valid RSS/Atom feed".to_string(),
                    });
                    continue;
                }
                let parsed =
                    parse_safety_feed_xml(&body, entry.id, entry.kind, query_filter, remaining);
                items.extend(parsed);
            }
            Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                platform: entry.id.to_string(),
                detail: e.to_string(),
            }),
        }
    }
}

/// Executes a zero-key public safety / recall / health lookup.
///
/// Always populates [`SafetyReport::disclaimer`] with [`SAFETY_DISCLAIMER`].
pub async fn search_safety(
    fetcher: Arc<dyn Fetcher>,
    query: SafetyQuery,
) -> SocialResult<SafetyReport> {
    let trimmed = query.query.trim();
    let is_feed_browse = query.country.is_some() || query.region.is_some();
    if trimmed.is_empty() && !is_feed_browse {
        return Err(SocialError::EmptyQuery);
    }
    let started = Instant::now();
    let limit = query.limit.clamp(1, MAX_SAFETY_LIMIT);
    let mut items = Vec::new();
    let mut food_score = None;
    let mut warnings = Vec::new();
    let query_filter = (!trimmed.is_empty()).then_some(trimmed);

    let raw_country = query
        .country
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty());
    let norm_country = match raw_country {
        Some(raw) => match normalize_safety_country(raw) {
            Some(code) => Some(code),
            None => {
                warnings.push(PlatformDiagnostic::SourceError {
                    platform: "safety".to_string(),
                    detail: format!(
                        "unknown or unsupported safety country '{raw}'; supported codes: US, CA, GB, EU, IN, SG, JP, HK, AU, NZ, ZA, GLOBAL"
                    ),
                });
                return Ok(SafetyReport {
                    query: trimmed.to_string(),
                    category: query.category,
                    items,
                    food_score,
                    warnings,
                    elapsed_ms: elapsed_ms(started),
                    disclaimer: SAFETY_DISCLAIMER.to_string(),
                });
            }
        },
        None => None,
    };

    let use_regional_feeds = match (norm_country.as_deref(), query.region) {
        _ if matches!(query.category, SafetyCategory::FoodScore) => false,
        (Some("CA"), _) => false,
        (Some("GB"), _) if matches!(query.category, SafetyCategory::FoodRecall) => false,
        (Some("US"), _) => false,
        (Some(_), _) => true,
        (None, Some(r)) if r != SafetyRegion::Americas => true,
        _ => false,
    };

    if matches!(norm_country.as_deref(), Some("CA"))
        && !matches!(query.category, SafetyCategory::FoodScore)
    {
        let url = build_health_canada_recalls_url(trimmed, limit);
        match fetch_text(fetcher.as_ref(), api_get(url), "health-canada").await {
            Ok(body) => match parse_health_canada_json(&body, query_filter, limit) {
                Ok(v) => items = v,
                Err(e) => warnings.push(PlatformDiagnostic::SchemaChanged {
                    platform: "health-canada".to_string(),
                    detail: e.to_string(),
                }),
            },
            Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "health-canada".to_string(),
                detail: e.to_string(),
            }),
        }
    } else if matches!(norm_country.as_deref(), Some("GB"))
        && matches!(query.category, SafetyCategory::FoodRecall)
    {
        let url = build_uk_fsa_alerts_url(trimmed, limit);
        match fetch_text(fetcher.as_ref(), api_get(url), "uk-fsa").await {
            Ok(body) => match parse_uk_fsa_alerts_json(&body, query_filter, limit) {
                Ok(v) => items = v,
                Err(e) => warnings.push(PlatformDiagnostic::SchemaChanged {
                    platform: "uk-fsa".to_string(),
                    detail: e.to_string(),
                }),
            },
            Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                platform: "uk-fsa".to_string(),
                detail: e.to_string(),
            }),
        }
    } else if use_regional_feeds {
        let sources = select_safety_feed_sources(norm_country.as_deref(), query.region);
        fetch_safety_feeds(
            fetcher.as_ref(),
            &sources,
            query_filter,
            limit,
            &mut items,
            &mut warnings,
        )
        .await;
    } else {
        if trimmed.is_empty() {
            return Err(SocialError::EmptyQuery);
        }
        match query.category {
            SafetyCategory::All => {
                if is_bare_vehicle_make(trimmed) {
                    warnings.push(PlatformDiagnostic::SourceError {
                        platform: "safety".to_string(),
                        detail: format!(
                            "'{trimmed}' looks like a bare vehicle make; for vehicle recalls pass 'MAKE MODEL' + --year (e.g. --category vehicle-recall)"
                        ),
                    });
                }
                let (food_res, drug_res, device_res) = tokio::join!(
                    fetch_openfda_enforcement(
                        fetcher.as_ref(),
                        "food",
                        trimmed,
                        SafetyCategory::FoodRecall,
                        limit,
                    ),
                    fetch_openfda_enforcement(
                        fetcher.as_ref(),
                        "drug",
                        trimmed,
                        SafetyCategory::DrugRecall,
                        limit,
                    ),
                    fetch_openfda_enforcement(
                        fetcher.as_ref(),
                        "device",
                        trimmed,
                        SafetyCategory::DeviceRecall,
                        limit,
                    ),
                );
                for (recs, warn) in [food_res, drug_res, device_res] {
                    items.extend(recs);
                    if let Some(w) = warn {
                        warnings.push(w);
                    }
                }
                if items.len() > limit {
                    items.truncate(limit);
                }
            }
            SafetyCategory::FoodRecall => {
                let (recs, warn) = fetch_openfda_enforcement(
                    fetcher.as_ref(),
                    "food",
                    trimmed,
                    query.category,
                    limit,
                )
                .await;
                items = recs;
                if let Some(w) = warn {
                    warnings.push(w);
                }
            }
            SafetyCategory::DrugRecall => {
                let (recs, warn) = fetch_openfda_enforcement(
                    fetcher.as_ref(),
                    "drug",
                    trimmed,
                    query.category,
                    limit,
                )
                .await;
                items = recs;
                if let Some(w) = warn {
                    warnings.push(w);
                }
            }
            SafetyCategory::DeviceRecall => {
                let (recs, warn) = fetch_openfda_enforcement(
                    fetcher.as_ref(),
                    "device",
                    trimmed,
                    query.category,
                    limit,
                )
                .await;
                items = recs;
                if let Some(w) = warn {
                    warnings.push(w);
                }
            }
            SafetyCategory::DrugLabel => {
                let url = build_dailymed_spl_url(trimmed, limit);
                match fetch_text(fetcher.as_ref(), api_get(url), "dailymed").await {
                    Ok(body) => match parse_dailymed_spl_json(&body, limit) {
                        Ok(v) => items = v,
                        Err(e) => warnings.push(PlatformDiagnostic::SchemaChanged {
                            platform: "dailymed".to_string(),
                            detail: e.to_string(),
                        }),
                    },
                    Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                        platform: "dailymed".to_string(),
                        detail: e.to_string(),
                    }),
                }
            }
            SafetyCategory::RxNorm => {
                let url = build_rxnorm_drugs_url(trimmed);
                match fetch_text(fetcher.as_ref(), api_get(url), "rxnorm").await {
                    Ok(body) => match parse_rxnorm_drugs_json(&body, limit) {
                        Ok(v) => items = v,
                        Err(e) => warnings.push(PlatformDiagnostic::SchemaChanged {
                            platform: "rxnorm".to_string(),
                            detail: e.to_string(),
                        }),
                    },
                    Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                        platform: "rxnorm".to_string(),
                        detail: e.to_string(),
                    }),
                }
            }
            SafetyCategory::ProductRecall => {
                let url = build_cpsc_recall_url(trimmed);
                match fetch_text(fetcher.as_ref(), api_get(url), "cpsc").await {
                    Ok(body) => match parse_cpsc_recall_json(&body, limit) {
                        Ok(v) => items = v,
                        Err(e) => warnings.push(PlatformDiagnostic::SchemaChanged {
                            platform: "cpsc".to_string(),
                            detail: e.to_string(),
                        }),
                    },
                    Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                        platform: "cpsc".to_string(),
                        detail: e.to_string(),
                    }),
                }
            }
            SafetyCategory::VehicleRecall => {
                let mut parts = trimmed.splitn(2, char::is_whitespace);
                let make = parts.next().unwrap_or_default().trim();
                let model = parts.next().unwrap_or_default().trim();
                if make.is_empty() || model.is_empty() || query.model_year.is_none() {
                    return Err(SocialError::InvalidInput(
                        "vehicle-recall requires 'MAKE MODEL' query and model_year".to_string(),
                    ));
                }
                let year = query.model_year.unwrap_or(2024);
                let url = build_nhtsa_recalls_url(make, model, year);
                match fetch_text(fetcher.as_ref(), api_get(url), "nhtsa").await {
                    Ok(body) => match parse_nhtsa_recalls_json(&body, limit) {
                        Ok(v) => items = v,
                        Err(e) => warnings.push(PlatformDiagnostic::SchemaChanged {
                            platform: "nhtsa".to_string(),
                            detail: e.to_string(),
                        }),
                    },
                    Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                        platform: "nhtsa".to_string(),
                        detail: e.to_string(),
                    }),
                }
            }
            SafetyCategory::FinancialComplaint => {
                let url = build_cfpb_complaints_url(trimmed, limit);
                match fetch_text(fetcher.as_ref(), api_get(url), "cfpb").await {
                    Ok(body) => match parse_cfpb_complaints_json(&body, limit) {
                        Ok(v) => items = v,
                        Err(e) => warnings.push(PlatformDiagnostic::SchemaChanged {
                            platform: "cfpb".to_string(),
                            detail: e.to_string(),
                        }),
                    },
                    Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                        platform: "cfpb".to_string(),
                        detail: e.to_string(),
                    }),
                }
            }
            SafetyCategory::DrugPricing => {
                let url = build_nadac_url(trimmed, limit);
                match fetch_text(fetcher.as_ref(), api_get(url), "medicaid-nadac").await {
                    Ok(body) => match parse_nadac_json(&body, limit) {
                        Ok(v) => items = v,
                        Err(e) => warnings.push(PlatformDiagnostic::SchemaChanged {
                            platform: "medicaid-nadac".to_string(),
                            detail: e.to_string(),
                        }),
                    },
                    Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                        platform: "medicaid-nadac".to_string(),
                        detail: e.to_string(),
                    }),
                }
            }
            SafetyCategory::FoodScore => {
                let is_barcode = !trimmed.is_empty() && trimmed.chars().all(|c| c.is_ascii_digit());
                if is_barcode {
                    let url = build_open_food_facts_product_url(trimmed);
                    match fetch_text(fetcher.as_ref(), api_get(url), "open-food-facts").await {
                        Ok(body) => match parse_open_food_facts_score(&body) {
                            Ok(score) => food_score = Some(score),
                            Err(e) => warnings.push(PlatformDiagnostic::SchemaChanged {
                                platform: "open-food-facts".to_string(),
                                detail: e.to_string(),
                            }),
                        },
                        Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                            platform: "open-food-facts".to_string(),
                            detail: e.to_string(),
                        }),
                    }
                } else {
                    let url = build_open_food_facts_search_url(trimmed);
                    match fetch_text(fetcher.as_ref(), api_get(url), "open-food-facts").await {
                        Ok(body) => match extract_open_food_facts_top_product_score(&body) {
                            Ok(score) => food_score = Some(score),
                            Err(e) => warnings.push(PlatformDiagnostic::SchemaChanged {
                                platform: "open-food-facts".to_string(),
                                detail: e.to_string(),
                            }),
                        },
                        Err(e) => warnings.push(PlatformDiagnostic::SourceError {
                            platform: "open-food-facts".to_string(),
                            detail: e.to_string(),
                        }),
                    }
                }
            }
        }
    }

    if query.text_only {
        for rec in &mut items {
            rec.summary = truncate_chars(&rec.summary, 160);
        }
    }

    Ok(SafetyReport {
        query: trimmed.to_string(),
        category: query.category,
        items,
        food_score,
        warnings,
        elapsed_ms: elapsed_ms(started),
        disclaimer: SAFETY_DISCLAIMER.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    const FIXTURE_OPENFDA: &str = r#"{
        "results": [{
            "recall_number": "F-0123-2026",
            "classification": "Class I",
            "report_date": "20260201",
            "product_description": "Organic Almond Butter 16oz",
            "reason_for_recall": "Potential undeclared peanut allergen.",
            "recalling_firm": "Example Foods LLC"
        }]
    }"#;

    const FIXTURE_DAILYMED: &str = r#"{
        "data": [{
            "setid": "abcd-1234",
            "title": "IBUPROFEN tablet",
            "published_date": "Jan 10, 2026",
            "spl_version": 5
        }]
    }"#;

    const FIXTURE_RXNORM: &str = r#"{
        "drugGroup": {
            "conceptGroup": [{
                "tty": "SBD",
                "conceptProperties": [{
                    "rxcui": "197806",
                    "name": "ibuprofen 200 MG Oral Tablet",
                    "synonym": "Advil 200 MG"
                }]
            }]
        }
    }"#;

    const FIXTURE_CPSC: &str = r#"[{
        "RecallNumber": "26-045",
        "RecallDate": "2026-01-20",
        "Title": "Lithium Battery Pack Recall",
        "Description": "Battery may overheat during charging.",
        "URL": "https://www.cpsc.gov/Recalls/2026/example",
        "Hazards": [{"Name": "Fire and burn hazard"}],
        "Manufacturers": [{"Name": "Acme Power Corp"}]
    }]"#;

    const FIXTURE_NHTSA: &str = r#"{
        "results": [{
            "NHTSACampaignNumber": "26V001000",
            "ReportReceivedDate": "05/01/2026",
            "Component": "AIR BAGS",
            "Manufacturer": "Example Motors",
            "Summary": "Passenger inflator may fail to deploy."
        }]
    }"#;

    const FIXTURE_CFPB: &str = r#"{
        "hits": {
            "hits": [{
                "_source": {
                    "complaint_id": "9988776",
                    "product": "Credit card",
                    "issue": "Billing disputes",
                    "company": "Example Bank",
                    "company_response": "Closed with explanation",
                    "date_received": "2026-02-05",
                    "complaint_what_happened": "Disputed duplicate charge."
                }
            }]
        }
    }"#;

    const FIXTURE_NADAC: &str = r#"{
        "results": [{
            "ndc": "00093-3109-05",
            "ndc_description": "IBUPROFEN 800MG TABLET",
            "nadac_per_unit": "0.0842",
            "pricing_unit": "EA",
            "effective_date": "2026-01-01",
            "classification_for_rate_setting": "G"
        }]
    }"#;

    const FIXTURE_OFF_EXCELLENT: &str = r#"{
        "status": 1,
        "code": "3017620422003",
        "product": {
            "product_name": "Organic Rolled Oats",
            "brands": "Nature Mill",
            "nutriscore_grade": "a",
            "nova_group": 1,
            "additives_tags": [],
            "labels_tags": ["en:organic"]
        }
    }"#;

    const FIXTURE_OFF_POOR: &str = r#"{
        "status": 1,
        "code": "0011223344556",
        "product": {
            "product_name": "Ultra Fizz Soda",
            "nutriscore_grade": "e",
            "nova_group": 4,
            "additives_tags": ["en:e150d", "en:e338", "en:e950", "en:e951", "en:e211", "en:e330"],
            "labels_tags": []
        }
    }"#;

    #[test]
    fn yuka_score_edge_cases_clamped_and_deterministic() {
        let best = calculate_yuka_score(Some("A"), Some(1), 0, true);
        assert_eq!(best.score, 100);
        assert_eq!(yuka_grade(best.score), "Excellent");

        let worst = calculate_yuka_score(Some("e"), Some(4), 10, false);
        assert_eq!(worst.score, 0);
        assert_eq!(worst.additives_penalty, -30);
        assert_eq!(yuka_grade(worst.score), "Poor");

        let unknown = calculate_yuka_score(None, None, 0, false);
        assert_eq!(unknown.score, 50);
        assert_eq!(yuka_grade(unknown.score), "Good");
    }

    #[test]
    fn parsers_handle_all_safety_fixtures() {
        let fda = parse_openfda_enforcement_json(FIXTURE_OPENFDA, SafetyCategory::FoodRecall, 5)
            .expect("openfda");
        assert_eq!(fda[0].identifier.as_deref(), Some("F-0123-2026"));
        assert_eq!(fda[0].status_or_severity.as_deref(), Some("Class I"));

        let dm = parse_dailymed_spl_json(FIXTURE_DAILYMED, 5).expect("dailymed");
        assert_eq!(dm[0].identifier.as_deref(), Some("abcd-1234"));

        let rx = parse_rxnorm_drugs_json(FIXTURE_RXNORM, 5).expect("rxnorm");
        assert_eq!(rx[0].identifier.as_deref(), Some("197806"));

        let cpsc = parse_cpsc_recall_json(FIXTURE_CPSC, 5).expect("cpsc");
        assert_eq!(cpsc[0].identifier.as_deref(), Some("26-045"));
        assert_eq!(cpsc[0].firm_or_company.as_deref(), Some("Acme Power Corp"));

        let nhtsa = parse_nhtsa_recalls_json(FIXTURE_NHTSA, 5).expect("nhtsa");
        assert_eq!(nhtsa[0].identifier.as_deref(), Some("26V001000"));

        let cfpb = parse_cfpb_complaints_json(FIXTURE_CFPB, 5).expect("cfpb");
        assert_eq!(cfpb[0].identifier.as_deref(), Some("9988776"));

        let nadac = parse_nadac_json(FIXTURE_NADAC, 5).expect("nadac");
        assert_eq!(nadac[0].status_or_severity.as_deref(), Some("$0.0842/EA"));

        let good = parse_open_food_facts_score(FIXTURE_OFF_EXCELLENT).expect("off good");
        assert_eq!(good.score, 100);
        assert!(good.is_organic);

        let poor = parse_open_food_facts_score(FIXTURE_OFF_POOR).expect("off poor");
        assert_eq!(poor.score, 0);
        assert_eq!(poor.additives_count, 6);
    }

    #[tokio::test]
    async fn search_safety_food_score_includes_disclaimer() {
        let mock =
            Arc::new(MockFetcher::new().with_json("openfoodfacts.org", FIXTURE_OFF_EXCELLENT));
        let report = search_safety(
            mock,
            SafetyQuery::new("3017620422003", SafetyCategory::FoodScore),
        )
        .await
        .expect("safety");
        assert_eq!(report.disclaimer, SAFETY_DISCLAIMER);
        assert_eq!(report.food_score.as_ref().map(|s| s.score), Some(100));
        assert!(report.format_markdown().contains("NOT medical"));
    }

    const FIXTURE_HEALTH_CANADA: &str = r#"{
        "results": [{
            "recallId": "RA-77123",
            "title": "Example Baby Carrier recalled due to buckle hazard",
            "category": ["Consumer products"],
            "date_published": 1700000000,
            "url": "/recall-alert-rappel-avis/hc-sc/2026/77123r-eng.php",
            "summary": "Consumers should stop using the carrier immediately."
        }]
    }"#;

    const FIXTURE_UK_FSA: &str = r#"{
        "items": [{
            "notation": "FSA-AA-12-2026",
            "title": "Example Foods recalls Oat Bar because of undeclared milk",
            "alertURL": "https://www.food.gov.uk/news-alerts/alert/fsa-aa-12-2026",
            "created": "2026-02-10T10:00:00Z",
            "status": { "label": "Published" },
            "problem": [{ "riskStatement": "Possible health risk for anyone with a milk allergy." }]
        }]
    }"#;

    const FIXTURE_SAFETY_RSS: &str = r#"<rss version="2.0"><channel>
        <item>
            <title>ACCC Recall: Portable Heater Overheating Risk</title>
            <link>https://www.productsafety.gov.au/recalls/example-heater</link>
            <pubDate>Tue, 10 Feb 2026 09:00:00 GMT</pubDate>
            <description>Unit may overheat and cause a fire hazard.</description>
        </item>
        <item>
            <title>Unrelated Recall Notice</title>
            <link>https://www.productsafety.gov.au/recalls/other</link>
            <description>Different product entirely.</description>
        </item>
    </channel></rss>"#;

    #[test]
    fn list_safety_sources_filters_by_region_and_country() {
        let all = list_safety_sources(None, None);
        assert!(all.len() >= 20);

        let americas = list_safety_sources(Some(SafetyRegion::Americas), None);
        assert!(americas.iter().any(|s| s.id == "us-openfda-food"));
        assert!(americas.iter().any(|s| s.id == "ca-health-canada-recalls"));

        let uk = list_safety_sources(None, Some("uk"));
        assert!(uk.iter().any(|s| s.id == "gb-fsa-food-alerts"));
        assert!(uk.iter().all(|s| s.country == "GB"));

        let oceania = list_safety_sources(Some(SafetyRegion::Oceania), None);
        assert!(oceania.iter().any(|s| s.id == "au-accc-product-safety"));
        assert!(oceania.iter().any(|s| s.id == "au-tga-alerts"));
        assert!(oceania.iter().any(|s| s.id == "au-fsanz-recalls"));

        let africa = list_safety_sources(Some(SafetyRegion::Africa), None);
        assert!(africa.iter().any(|s| s.id == "za-sahpra-alerts"));

        let asia = list_safety_sources(Some(SafetyRegion::Asia), None);
        assert!(asia.iter().any(|s| s.id == "sg-sfa-recalls"));
        assert!(asia.iter().any(|s| s.id == "jp-caa-mhlw-recalls"));
        assert!(asia.iter().any(|s| s.id == "hk-cfs-alerts"));

        assert_eq!(
            "europe".parse::<SafetyRegion>().unwrap(),
            SafetyRegion::Europe
        );
        assert!("mars".parse::<SafetyRegion>().is_err());
    }

    #[test]
    fn global_parsers_handle_health_canada_uk_fsa_and_rss() {
        let hc = parse_health_canada_json(FIXTURE_HEALTH_CANADA, Some("carrier"), 5)
            .expect("health canada");
        assert_eq!(hc.len(), 1);
        assert_eq!(hc[0].identifier.as_deref(), Some("RA-77123"));
        assert_eq!(
            hc[0].url.as_deref(),
            Some(
                "https://healthycanadians.gc.ca/recall-alert-rappel-avis/hc-sc/2026/77123r-eng.php"
            )
        );

        let fsa = parse_uk_fsa_alerts_json(FIXTURE_UK_FSA, Some("milk"), 5).expect("uk fsa");
        assert_eq!(fsa.len(), 1);
        assert_eq!(fsa[0].identifier.as_deref(), Some("FSA-AA-12-2026"));
        assert_eq!(fsa[0].status_or_severity.as_deref(), Some("Published"));
        assert!(fsa[0].summary.contains("milk allergy"));

        let rss = parse_safety_feed_xml(
            FIXTURE_SAFETY_RSS,
            "au-accc",
            SafetyCategory::ProductRecall,
            Some("heater"),
            5,
        );
        assert_eq!(rss.len(), 1);
        assert_eq!(rss[0].source, "au-accc");
        assert!(rss[0].title.contains("Portable Heater"));
    }

    #[tokio::test]
    async fn search_safety_dispatches_canada_and_uk_regional_sources() {
        let mock: Arc<dyn Fetcher> = Arc::new(
            MockFetcher::new()
                .with_json("healthycanadians.gc.ca", FIXTURE_HEALTH_CANADA)
                .with_json("data.food.gov.uk", FIXTURE_UK_FSA),
        );
        let ca = search_safety(
            Arc::clone(&mock),
            SafetyQuery::new("carrier", SafetyCategory::ProductRecall)
                .with_country(Some("CA".to_string())),
        )
        .await
        .expect("ca safety");
        assert_eq!(ca.items.len(), 1);
        assert_eq!(ca.items[0].source, "health-canada");

        let gb = search_safety(
            mock,
            SafetyQuery::new("oat", SafetyCategory::FoodRecall)
                .with_country(Some("UK".to_string())),
        )
        .await
        .expect("uk safety");
        assert_eq!(gb.items.len(), 1);
        assert_eq!(gb.items[0].source, "uk-fsa");
    }

    const FIXTURE_ATOM_FEED: &str = r#"<?xml version="1.0" encoding="utf-8"?>
    <feed xmlns="http://www.w3.org/2005/Atom">
        <title>UK MHRA Drug and Device Alerts</title>
        <entry>
            <title>Class 2 Medicines Recall: Example Ibuprofen Batch</title>
            <link href="https://www.gov.uk/drug-device-alerts/example-recall"/>
            <updated>2026-02-11T12:00:00Z</updated>
            <summary>Recall due to packaging defect affecting ibuprofen tablets.</summary>
        </entry>
    </feed>"#;

    const FIXTURE_EU_RSS: &str = r#"<rss version="2.0"><channel>
        <item>
            <title>EU Safety Gate Alert: Defective USB Charger</title>
            <link>https://ec.europa.eu/safety-gate-alerts/example-charger</link>
            <description>Risk of electric shock from defective charger.</description>
        </item>
    </channel></rss>"#;

    const FIXTURE_ASIA_RSS: &str = r#"<rss version="2.0"><channel>
        <item>
            <title>CDSCO Alert: Contaminated Cough Syrup Recall</title>
            <link>https://cdsco.gov.in/alerts/example-syrup</link>
            <description>Substandard batch recalled across India.</description>
        </item>
    </channel></rss>"#;

    const FIXTURE_AFRICA_RSS: &str = r#"<rss version="2.0"><channel>
        <item>
            <title>SAHPRA Safety Alert: Counterfeit Antimalarial Batch</title>
            <link>https://www.sahpra.org.za/alert/example-batch</link>
            <description>Patients advised to verify batch number with pharmacist.</description>
        </item>
    </channel></rss>"#;

    const FIXTURE_WHO_RSS: &str = r#"<rss version="2.0"><channel>
        <item>
            <title>WHO Medical Product Alert N1/2026: Falsified Vaccine</title>
            <link>https://www.who.int/news/item/example-alert</link>
            <description>Global warning concerning falsified medical product.</description>
        </item>
    </channel></rss>"#;

    #[test]
    fn normalize_country_and_region_handle_aliases_and_garbage() {
        assert_eq!(normalize_safety_country("UK").as_deref(), Some("GB"));
        assert_eq!(
            normalize_safety_country("  united kingdom! ").as_deref(),
            Some("GB")
        );
        assert_eq!(normalize_safety_country("England").as_deref(), Some("GB"));
        assert_eq!(normalize_safety_country("U.S.").as_deref(), Some("US"));
        assert_eq!(
            normalize_safety_country("united-states").as_deref(),
            Some("US")
        );
        assert_eq!(normalize_safety_country("USA").as_deref(), Some("US"));
        assert_eq!(normalize_safety_country("(India)").as_deref(), Some("IN"));
        assert_eq!(normalize_safety_country("canada").as_deref(), Some("CA"));
        assert_eq!(normalize_safety_country("Australia").as_deref(), Some("AU"));
        assert_eq!(normalize_safety_country("Japan").as_deref(), Some("JP"));
        assert_eq!(normalize_safety_country("Singapore").as_deref(), Some("SG"));
        assert_eq!(normalize_safety_country("Hong_Kong").as_deref(), Some("HK"));
        assert_eq!(
            normalize_safety_country("South Africa").as_deref(),
            Some("ZA")
        );
        assert_eq!(
            normalize_safety_country("European Union").as_deref(),
            Some("EU")
        );
        assert_eq!(normalize_safety_country("europe").as_deref(), Some("EU"));
        assert_eq!(normalize_safety_country("").as_deref(), None);
        assert_eq!(normalize_safety_country("   ").as_deref(), None);
        assert_eq!(normalize_safety_country("!!!").as_deref(), None);
        assert_eq!(normalize_safety_country("mars").as_deref(), None);
        assert_eq!(normalize_safety_country("12345").as_deref(), None);

        assert_eq!(region_for_country("US"), Some(SafetyRegion::Americas));
        assert_eq!(region_for_country("CA"), Some(SafetyRegion::Americas));
        assert_eq!(region_for_country("UK"), Some(SafetyRegion::Europe));
        assert_eq!(region_for_country("EU"), Some(SafetyRegion::Europe));
        assert_eq!(region_for_country("IN"), Some(SafetyRegion::Asia));
        assert_eq!(region_for_country("SG"), Some(SafetyRegion::Asia));
        assert_eq!(region_for_country("JP"), Some(SafetyRegion::Asia));
        assert_eq!(region_for_country("HK"), Some(SafetyRegion::Asia));
        assert_eq!(region_for_country("AU"), Some(SafetyRegion::Oceania));
        assert_eq!(region_for_country("NZ"), Some(SafetyRegion::Oceania));
        assert_eq!(region_for_country("ZA"), Some(SafetyRegion::Africa));
        assert_eq!(region_for_country("mars"), None);
    }

    #[tokio::test]
    async fn search_safety_dispatches_all_continent_rss_and_atom_feeds() {
        let mock: Arc<dyn Fetcher> = Arc::new(
            MockFetcher::new()
                .with_xml("gov.uk/drug-device-alerts.atom", FIXTURE_ATOM_FEED)
                .with_xml("ec.europa.eu/safety-gate-alerts", FIXTURE_EU_RSS)
                .with_status("webgate.ec.europa.eu/rasff", 503, "text/plain", "down")
                .with_html("ema.europa.eu/en/news.xml", "<html>not xml</html>")
                .with_xml("cdsco.gov.in", FIXTURE_ASIA_RSS)
                .with_status("fssai.gov.in", 500, "text/plain", "error")
                .with_xml("productsafety.gov.au/rss/recalls.xml", FIXTURE_SAFETY_RSS)
                .with_xml("sahpra.org.za/feed/", FIXTURE_AFRICA_RSS)
                .with_xml("who.int/rss-feeds/news-english.xml", FIXTURE_WHO_RSS),
        );

        // Europe by country ("EU") with partial failure resilience (RASFF 503, EMA non-XML)
        let eu = search_safety(
            Arc::clone(&mock),
            SafetyQuery::new("charger", SafetyCategory::ProductRecall)
                .with_country(Some("European Union".to_string())),
        )
        .await
        .expect("eu safety");
        assert_eq!(eu.items.len(), 1);
        assert_eq!(eu.items[0].source, "eu-safety-gate");
        assert_eq!(eu.warnings.len(), 2);
        assert_eq!(eu.disclaimer, SAFETY_DISCLAIMER);

        // UK Atom feed for non-food category
        let gb_drug = search_safety(
            Arc::clone(&mock),
            SafetyQuery::new("ibuprofen", SafetyCategory::DrugRecall)
                .with_country(Some("England".to_string())),
        )
        .await
        .expect("gb drug safety");
        assert_eq!(gb_drug.items.len(), 1);
        assert_eq!(gb_drug.items[0].source, "gb-mhra-alerts");

        // Asia by country ("India") with partial failure resilience (FSSAI 500)
        let india = search_safety(
            Arc::clone(&mock),
            SafetyQuery::new("syrup", SafetyCategory::DrugRecall)
                .with_country(Some("India".to_string())),
        )
        .await
        .expect("in safety");
        assert_eq!(india.items.len(), 1);
        assert_eq!(india.items[0].source, "in-cdsco");
        assert_eq!(india.warnings.len(), 1);

        // Oceania by country ("Australia") with blank query (browse top alerts)
        let au = search_safety(
            Arc::clone(&mock),
            SafetyQuery::new("", SafetyCategory::ProductRecall)
                .with_country(Some("Australia".to_string())),
        )
        .await
        .expect("au browse");
        assert_eq!(au.items.len(), 2);
        assert_eq!(au.items[0].source, "au-accc-product-safety");

        // Africa by region
        let za = search_safety(
            Arc::clone(&mock),
            SafetyQuery::new("antimalarial", SafetyCategory::DrugRecall)
                .with_region(Some(SafetyRegion::Africa)),
        )
        .await
        .expect("africa safety");
        assert_eq!(za.items.len(), 1);
        assert_eq!(za.items[0].source, "za-sahpra-alerts");

        // Global WHO by region
        let who = search_safety(
            Arc::clone(&mock),
            SafetyQuery::new("vaccine", SafetyCategory::DrugRecall)
                .with_region(Some(SafetyRegion::Global)),
        )
        .await
        .expect("global who safety");
        assert_eq!(who.items.len(), 1);
        assert_eq!(who.items[0].source, "global-who-medical-alerts");
    }

    #[tokio::test]
    async fn search_safety_unknown_country_returns_empty_report_with_warning() {
        let mock: Arc<dyn Fetcher> = Arc::new(MockFetcher::new());
        let report = search_safety(
            mock,
            SafetyQuery::new("milk", SafetyCategory::FoodRecall)
                .with_country(Some("MARS".to_string())),
        )
        .await
        .expect("unknown country report");
        assert!(report.items.is_empty());
        assert_eq!(report.disclaimer, SAFETY_DISCLAIMER);
        assert_eq!(report.warnings.len(), 1);
        let msg = format!("{:?}", report.warnings[0]);
        assert!(msg.contains("MARS"));
    }

    #[test]
    fn openfda_url_quotes_multi_word_lucene_queries() {
        let url = build_openfda_enforcement_url("food", "peanut butter", 5);
        assert!(url.contains("%22peanut%20butter%22"));
        let single = build_openfda_enforcement_url("drug", "ibuprofen", 5);
        assert!(single.contains("search=ibuprofen&"));
        assert_eq!(
            "auto".parse::<SafetyCategory>().unwrap(),
            SafetyCategory::All
        );
        assert_eq!(
            "all".parse::<SafetyCategory>().unwrap(),
            SafetyCategory::All
        );
    }

    #[tokio::test]
    async fn openfda_404_no_matches_is_empty_and_all_fans_out() {
        use bs_core::traits::{FetchRequest, FetchResponse};

        struct OpenFdaTestFetcher;

        #[async_trait::async_trait]
        impl Fetcher for OpenFdaTestFetcher {
            async fn fetch(&self, req: FetchRequest) -> bs_core::error::Result<FetchResponse> {
                let (status, body) = if req.url.contains("/food/enforcement.json") {
                    (
                        404,
                        r#"{"error":{"code":"NOT_FOUND","message":"No matches found!"}}"#,
                    )
                } else if req.url.contains("/drug/enforcement.json") {
                    (
                        200,
                        r#"{"results":[{"recall_number":"D-1","product_description":"Drug Recall Item","classification":"Class II","report_date":"20260101","reason_for_recall":"Labeling"}]}"#,
                    )
                } else {
                    (
                        200,
                        r#"{"results":[{"recall_number":"Z-1","product_description":"Device Recall Item","classification":"Class I","report_date":"20260102","reason_for_recall":"Battery"}]}"#,
                    )
                };
                Ok(FetchResponse {
                    url: req.url,
                    status,
                    headers: Vec::new(),
                    content_type: "application/json".to_string(),
                    charset: None,
                    body: body.as_bytes().to_vec().into(),
                    elapsed_ms: 1,
                    title: None,
                    text: None,
                })
            }
        }

        let report = search_safety(
            Arc::new(OpenFdaTestFetcher),
            SafetyQuery::new("tylenol", SafetyCategory::All).with_limit(10),
        )
        .await
        .expect("safety all");
        assert!(report.warnings.is_empty());
        assert_eq!(report.items.len(), 2);
        assert!(report.items.iter().any(|i| i.source == "openfda-drug"));
        assert!(report.items.iter().any(|i| i.source == "openfda-device"));
    }

    #[tokio::test]
    async fn openfda_fetch_error_http_404_returns_empty_without_warning() {
        use bs_core::traits::{FetchRequest, FetchResponse};

        struct OpenFdaErr404Fetcher;

        #[async_trait::async_trait]
        impl Fetcher for OpenFdaErr404Fetcher {
            async fn fetch(&self, _req: FetchRequest) -> bs_core::error::Result<FetchResponse> {
                Err(bs_core::BeastError::HttpStatus(404))
            }
        }

        let (items, warning) = fetch_openfda_enforcement(
            &OpenFdaErr404Fetcher,
            "food",
            "nonexistent-item",
            SafetyCategory::FoodRecall,
            5,
        )
        .await;
        assert!(items.is_empty());
        assert!(warning.is_none());
    }

    #[test]
    fn cpsc_and_nhtsa_parsers_reject_cached_200_html_pages() {
        let html_maintenance = "\u{feff}  <!DOCTYPE html><html><body><h1>Scheduled Maintenance</h1><p>Temporarily unavailable.</p></body></html>";
        let html_challenge = "<html><head><title>Just a moment...</title></head><body>Cloudflare challenge</body></html>";
        let html_error = "<html><body><h1>502 Bad Gateway</h1></body></html>";

        for (body, expected_kind) in [
            (html_maintenance, "maintenance"),
            (html_challenge, "challenge/bot-protection"),
            (html_error, "error/interstitial"),
        ] {
            let cpsc_err = parse_cpsc_recall_json(body, 5).expect_err("cpsc must reject HTML");
            assert!(
                matches!(&cpsc_err, SocialError::SchemaChanged { platform, detail } if platform == "cpsc" && detail.contains(expected_kind) && detail.contains("HTML")),
                "unexpected cpsc error: {cpsc_err:?}"
            );

            let nhtsa_err = parse_nhtsa_recalls_json(body, 5).expect_err("nhtsa must reject HTML");
            assert!(
                matches!(&nhtsa_err, SocialError::SchemaChanged { platform, detail } if platform == "nhtsa" && detail.contains(expected_kind) && detail.contains("HTML")),
                "unexpected nhtsa error: {nhtsa_err:?}"
            );
        }
    }

    #[tokio::test]
    async fn search_safety_cpsc_and_nhtsa_emit_diagnostic_on_cached_200_html() {
        let mock: Arc<dyn Fetcher> = Arc::new(
            MockFetcher::new()
                .with_status(
                    "saferproducts.gov",
                    200,
                    "text/html",
                    "<!DOCTYPE html><html><body>Service Unavailable - Maintenance</body></html>",
                )
                .with_status(
                    "api.nhtsa.gov",
                    200,
                    "text/html",
                    "<html><head><title>Just a moment...</title></head><body>challenge</body></html>",
                ),
        );

        let cpsc_report = search_safety(
            Arc::clone(&mock),
            SafetyQuery::new("heater", SafetyCategory::ProductRecall),
        )
        .await
        .expect("cpsc report");
        assert!(cpsc_report.items.is_empty());
        assert_eq!(cpsc_report.disclaimer, SAFETY_DISCLAIMER);
        assert_eq!(cpsc_report.warnings.len(), 1);
        assert!(matches!(
            &cpsc_report.warnings[0],
            PlatformDiagnostic::SchemaChanged { platform, detail }
                if platform == "cpsc" && detail.contains("HTML") && detail.contains("maintenance")
        ));

        let nhtsa_report = search_safety(
            mock,
            SafetyQuery::new("honda civic", SafetyCategory::VehicleRecall)
                .with_model_year(Some(2022)),
        )
        .await
        .expect("nhtsa report");
        assert!(nhtsa_report.items.is_empty());
        assert_eq!(nhtsa_report.disclaimer, SAFETY_DISCLAIMER);
        assert_eq!(nhtsa_report.warnings.len(), 1);
        assert!(matches!(
            &nhtsa_report.warnings[0],
            PlatformDiagnostic::SchemaChanged { platform, detail }
                if platform == "nhtsa" && detail.contains("HTML") && detail.contains("challenge")
        ));
    }

    #[test]
    fn global_safety_endpoints_expand_zero_key_international_coverage() {
        let all = list_global_safety_endpoints(None, None);
        assert!(all.len() >= 8);
        assert!(
            all.iter()
                .all(|e| e.zero_key && e.url.starts_with("https://"))
        );
        assert_eq!(
            zero_key_safety_endpoint_count(),
            SAFETY_SOURCE_REGISTRY.len() + all.len()
        );
        assert!(!list_global_safety_endpoints(Some(SafetyRegion::Oceania), Some("NZ")).is_empty());
        assert!(!list_global_safety_endpoints(Some(SafetyRegion::Europe), Some("FR")).is_empty());
        assert!(!list_global_safety_endpoints(Some(SafetyRegion::Americas), Some("BR")).is_empty());
        assert!(!list_global_safety_endpoints(Some(SafetyRegion::Asia), Some("KR")).is_empty());
    }

    #[test]
    fn openfda_endpoint_urls_include_optional_key_and_parse_all_five() {
        let u = build_openfda_endpoint_url_with_key(
            OpenFdaEndpoint::FiveTenK,
            "cardiac stent",
            5,
            Some("test-key-123"),
        );
        assert!(u.contains("/device/510k.json"));
        assert!(u.contains("api_key=test%2Dkey%2D123"));

        let no_key = build_openfda_endpoint_url_with_key(OpenFdaEndpoint::Ndc, "aspirin", 3, None);
        assert!(no_key.contains("/drug/ndc.json"));
        assert!(!no_key.contains("api_key="));

        let ev = parse_openfda_endpoint_json(
            r#"{"results":[{"safetyreportid":"1001","serious":"1","receiptdate":"20260101","primarysource":{"reportercountry":"US"},"patient":{"drug":[{"medicinalproduct":"ASPIRIN"}],"reaction":[{"reactionmeddrapt":"Nausea"}]}}]}"#,
            OpenFdaEndpoint::Event,
            5,
        )
        .expect("event");
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].source, "openfda-event");
        assert_eq!(ev[0].status_or_severity.as_deref(), Some("serious"));
        assert!(ev[0].summary.contains("Nausea"));

        let lbl = parse_openfda_endpoint_json(
            r#"{"results":[{"set_id":"abc","effective_time":"20250101","openfda":{"brand_name":["Tylenol"],"manufacturer_name":["J&J"],"route":["ORAL"]},"indications_and_usage":["Pain relief"]}]}"#,
            OpenFdaEndpoint::Label,
            5,
        )
        .expect("label");
        assert_eq!(lbl[0].title, "Tylenol");
        assert_eq!(lbl[0].summary, "Pain relief");

        let dfa = parse_openfda_endpoint_json(
            r#"{"results":[{"application_number":"NDA019800","sponsor_name":"Pfizer","products":[{"brand_name":"Lipitor","marketing_status":"Prescription","dosage_form":"TABLET","route":"ORAL"}],"submissions":[{"submission_status_date":"19961217"}]}]}"#,
            OpenFdaEndpoint::DrugsFda,
            5,
        )
        .expect("drugsfda");
        assert_eq!(dfa[0].identifier.as_deref(), Some("NDA019800"));
        assert_eq!(dfa[0].title, "Lipitor");

        let k = parse_openfda_endpoint_json(
            r#"{"results":[{"k_number":"K123456","device_name":"Smart Pulse Oximeter","applicant":"MedTech Inc","decision_code":"SESE","decision_date":"2025-02-01","decision_description":"Substantially Equivalent"}]}"#,
            OpenFdaEndpoint::FiveTenK,
            5,
        )
        .expect("510k");
        assert_eq!(k[0].identifier.as_deref(), Some("K123456"));
        assert!(k[0].url.as_deref().unwrap().contains("K123456"));

        let ndc = parse_openfda_endpoint_json(
            r#"{"results":[{"product_ndc":"0069-0150","brand_name":"Zithromax","generic_name":"azithromycin","dosage_form":"TABLET","labeler_name":"Pfizer Labs","marketing_category":"NDA","listing_expiration_date":"20271231"}]}"#,
            OpenFdaEndpoint::Ndc,
            5,
        )
        .expect("ndc");
        assert_eq!(ndc[0].identifier.as_deref(), Some("0069-0150"));
        assert!(ndc[0].summary.contains("azithromycin"));
    }

    #[tokio::test]
    async fn openfda_endpoint_treats_404_as_empty_result() {
        let mock = MockFetcher::new().with_status(
            "api.fda.gov/device/510k.json",
            404,
            "application/json",
            r#"{"error":{"code":"NOT_FOUND","message":"No matches found!"}}"#,
        );
        let (recs, warn) =
            fetch_openfda_endpoint(&mock, OpenFdaEndpoint::FiveTenK, "no-such-device", 5).await;
        assert!(recs.is_empty());
        assert!(warn.is_none());
    }
}
