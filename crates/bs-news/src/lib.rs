#![forbid(unsafe_code)]
//! Zero-key world news intelligence for Beast Search.
//!
//! Combines country-risk and maritime chokepoint monitoring, a real-time
//! aggregator source registry, trend-radar topic scoring, and the GDELT
//! zero-key JSON API into compact structured reports.

pub mod intel;

pub use intel::{
    CHOKEPOINT_REGISTRY, ChokepointInfo, DEFAULT_MAX_ITEMS, FeedFormat, GDELT_DOC_API_URL,
    INTEL_SOURCE_REGISTRY, IntelCategory, IntelDiagnostic, IntelError, IntelItem, IntelQuery,
    IntelReport, IntelResult, IntelSourceEntry, RiskLevel, TrendTopic, aggregate_trends,
    build_gdelt_doc_url, classify_risk, dedupe_items, detect_chokepoints, fetch_gdelt_intel,
    fetch_intel_brief, list_sources, normalize_title_key, normalize_url_key, parse_feed_xml,
    parse_gdelt_doc_json, sources_by_category,
};
