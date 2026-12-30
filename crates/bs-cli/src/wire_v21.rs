#![forbid(unsafe_code)]
//! CLI command handlers for v2.1 capabilities: `bs prospects`, `bs legal`, `bs safety`,
//! and `bs watch`.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use bs_core::Fetcher;
use bs_core::error::{BeastError, Result};
use bs_local::watch::{PriceSnapshot, StockStatus, WatchStateStore, format_watch_alert};
use bs_social::{
    LegalJurisdiction, LegalQuery, LegalSourceKind, ProspectMode, ProspectSource, ProspectsQuery,
    SafetyCategory, SafetyQuery, SafetyRegion, SocialService, list_legal_sources,
    list_safety_sources,
};

use crate::normalize::normalize_query;
use crate::wire::{build_services, print_json_or_pretty};

fn social_err(err: impl std::fmt::Display) -> BeastError {
    BeastError::ExtractionFailed(err.to_string())
}

fn local_err(err: impl std::fmt::Display) -> BeastError {
    BeastError::Config(err.to_string())
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn default_watch_state_path() -> PathBuf {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("beast-search").join("watch_state.json")
}

/// Executes `bs prospects <QUERY>`.
#[allow(clippy::too_many_arguments)]
pub async fn run_prospects(
    query: String,
    mode: String,
    sources: Vec<String>,
    ats_slugs: Vec<String>,
    app_id: Option<String>,
    country: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let parsed_mode = mode
        .parse::<ProspectMode>()
        .map_err(|e| BeastError::Config(e.to_string()))?;
    let mut parsed_sources = Vec::new();
    for s in &sources {
        let trimmed = s.trim();
        if !trimmed.is_empty() {
            parsed_sources.push(
                trimmed
                    .parse::<ProspectSource>()
                    .map_err(|e| BeastError::Config(e.to_string()))?,
            );
        }
    }
    let norm = normalize_query(&query);
    if limit == 0 {
        let report = bs_social::ProspectsReport {
            query: norm.normalized,
            mode: parsed_mode,
            safety_policy: bs_social::prospects::SAFETY_POLICY.to_string(),
            signals: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
        };
        print_json_or_pretty(
            &report,
            as_json,
            "No matching public prospect signals found.",
        );
        return Ok(());
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let mut pq = ProspectsQuery::new(norm.normalized, parsed_mode);
    if !parsed_sources.is_empty() {
        pq.sources = parsed_sources;
    }
    pq.ats_slugs = ats_slugs;
    pq.app_id = app_id;
    if let Some(cc) = country {
        pq.country = cc.to_ascii_lowercase();
    }
    pq.limit = limit.clamp(1, 100);
    let report = social.prospects(pq).await.map_err(social_err)?;
    let summary = if report.signals.is_empty() {
        "No matching public prospect signals found.".to_string()
    } else {
        report
            .signals
            .iter()
            .enumerate()
            .map(|(i, s)| {
                format!(
                    "{}. [{}] {} — {} ({})",
                    i + 1,
                    s.source.as_str(),
                    s.entity_name,
                    s.signal_title,
                    s.evidence_url
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    if !as_json {
        for w in &report.warnings {
            eprintln!("warn [prospects] {w:?}");
        }
        eprintln!("policy [prospects] {}", report.safety_policy);
    }
    print_json_or_pretty(&report, as_json, &summary);
    Ok(())
}

/// Executes `bs legal <QUERY>`.
pub async fn run_legal(
    query: Option<String>,
    country: Option<String>,
    kind: Option<String>,
    limit: usize,
    list_sources: bool,
    as_json: bool,
) -> Result<()> {
    let parsed_country = match country.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(raw.parse::<LegalJurisdiction>().map_err(social_err)?),
        None => None,
    };
    if list_sources {
        let sources = list_legal_sources(parsed_country);
        let summary = sources
            .iter()
            .map(|s| {
                format!(
                    "- [{}] {} ({}) — {}",
                    s.jurisdiction.code(),
                    s.name,
                    s.kind.as_str(),
                    s.url
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&sources, as_json, &summary);
        return Ok(());
    }
    let q = query.ok_or_else(|| {
        BeastError::Config("bs legal requires <query> or --list-sources".to_string())
    })?;
    let parsed_kind = match kind.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(raw.parse::<LegalSourceKind>().map_err(social_err)?),
        None => None,
    };
    let norm = normalize_query(&q);
    if limit == 0 {
        let report = bs_social::LegalReport {
            query: norm.normalized,
            jurisdictions: parsed_country.into_iter().collect(),
            items: Vec::new(),
            sources_consulted: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            disclaimer: bs_social::LEGAL_DISCLAIMER.to_string(),
        };
        print_json_or_pretty(&report, as_json, &report.format_markdown());
        return Ok(());
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let lq = LegalQuery::new(norm.normalized)
        .with_country(parsed_country)
        .with_kind(parsed_kind)
        .with_limit(limit);
    let report = social.legal(lq).await.map_err(social_err)?;
    if !as_json {
        for w in &report.warnings {
            eprintln!("warn [legal] {w:?}");
        }
    }
    print_json_or_pretty(&report, as_json, &report.format_markdown());
    Ok(())
}

/// Executes `bs safety <QUERY>` or `bs safety --list-sources`.
#[allow(clippy::too_many_arguments)]
pub async fn run_safety(
    query: Option<String>,
    category: String,
    country: Option<String>,
    region: Option<String>,
    model_year: Option<u16>,
    limit: usize,
    list_sources: bool,
    text_only: bool,
    as_json: bool,
) -> Result<()> {
    let parsed_region = match region.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(raw.parse::<SafetyRegion>().map_err(social_err)?),
        None => None,
    };
    if list_sources {
        let sources = list_safety_sources(parsed_region, country.as_deref());
        let summary = sources
            .iter()
            .map(|s| {
                format!(
                    "- [{} / {}] {} ({}) — {}",
                    s.region.as_str(),
                    s.country,
                    s.name,
                    s.kind.as_str(),
                    s.url
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&sources, as_json, &summary);
        return Ok(());
    }
    let q = query.ok_or_else(|| {
        BeastError::Config("bs safety requires <query> or --list-sources".to_string())
    })?;
    let parsed_cat = category.parse::<SafetyCategory>().map_err(|e| {
        BeastError::Config(format!("{e} (run 'bs safety --help' for valid categories)"))
    })?;
    let norm = normalize_query(&q);
    if limit == 0 {
        let (val, md) = empty_safety_report_payload(&norm.normalized, &category, parsed_cat);
        print_json_or_pretty(&val, as_json, &md);
        return Ok(());
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let sq = SafetyQuery::new(norm.normalized, parsed_cat)
        .with_limit(limit)
        .with_model_year(model_year)
        .with_country(country)
        .with_region(parsed_region)
        .with_text_only(text_only);
    let report = social.safety(sq).await.map_err(social_err)?;
    if !as_json {
        for w in &report.warnings {
            eprintln!("warn [safety] {w:?}");
        }
    }
    print_json_or_pretty(&report, as_json, &report.format_markdown());
    Ok(())
}

/// Executes `bs watch` (`check-price`, `check-page`, `status`).
#[allow(clippy::too_many_arguments)]
pub fn run_watch_price(
    key: String,
    price_cents: u64,
    currency: String,
    stock: String,
    url: Option<String>,
    state_file: Option<PathBuf>,
    as_json: bool,
) -> Result<()> {
    let parsed_stock = match stock.trim().to_ascii_lowercase().as_str() {
        "in" | "in_stock" | "in-stock" | "available" => StockStatus::InStock,
        "out" | "out_of_stock" | "out-of-stock" | "sold_out" => StockStatus::OutOfStock,
        _ => StockStatus::Unknown,
    };
    let store = WatchStateStore::new(state_file.unwrap_or_else(default_watch_state_path));
    let snapshot = PriceSnapshot {
        price_cents,
        currency: currency.to_ascii_uppercase(),
        stock: parsed_stock,
        observed_at_unix: now_unix_secs(),
        url,
    };
    let alerts = store
        .record_price_and_stock(&key, snapshot)
        .map_err(local_err)?;
    let summary = if alerts.is_empty() {
        format!("Recorded price for {key} (no new alerts).")
    } else {
        alerts
            .iter()
            .map(format_watch_alert)
            .collect::<Vec<_>>()
            .join("\n")
    };
    print_json_or_pretty(&alerts, as_json, &summary);
    Ok(())
}

/// Records a page snapshot in `WatchStateStore` and emits any `PageDiff` alert.
pub async fn run_watch_page(
    key: String,
    url: Option<String>,
    body: Option<String>,
    state_file: Option<PathBuf>,
    as_json: bool,
) -> Result<()> {
    let content = match (body, url) {
        (Some(b), _) => b,
        (None, Some(u)) => {
            let svc = build_services(false)?;
            let resp = svc
                .fetcher
                .fetch(bs_core::traits::FetchRequest {
                    url: u,
                    method: bs_core::traits::HttpMethod::Get,
                    ..Default::default()
                })
                .await?;
            String::from_utf8_lossy(&resp.body).to_string()
        }
        (None, None) => {
            return Err(BeastError::Config(
                "bs watch page requires either --url or --body".to_string(),
            ));
        }
    };
    let store = WatchStateStore::new(state_file.unwrap_or_else(default_watch_state_path));
    let alert = store
        .record_page_snapshot(&key, &content, now_unix_secs())
        .map_err(local_err)?;
    let summary = match &alert {
        Some(a) => format_watch_alert(a),
        None => format!("Recorded page snapshot for {key} (no diff)."),
    };
    print_json_or_pretty(&alert, as_json, &summary);
    Ok(())
}

/// Executes `bs markets` global zero-key source routing (read-only).
pub fn run_markets(
    query: Option<String>,
    country: Option<String>,
    category: Option<String>,
    limit: usize,
    offline: bool,
    as_json: bool,
) -> Result<()> {
    let parsed_category = match category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(
            bs_social::markets::MarketCategory::parse(raw).ok_or_else(|| {
                BeastError::Config(format!(
                    "unknown market category '{raw}'; expected one of: central-banks, equities, filings, crypto, defi, prediction, trade, commodities, sanctions, macro"
                ))
            })?,
        ),
        None => None,
    };
    let mq = bs_social::markets::MarketsQuery {
        query: query.unwrap_or_default(),
        country,
        category: parsed_category,
        limit: limit.min(100),
        offline,
    };
    let report = if offline {
        bs_social::markets::execute_markets_offline_or_stub(&mq)
    } else {
        bs_social::markets::route_markets(&mq)
    };
    let supported_countries_count = bs_social::markets::supported_market_countries().len();
    let payload = serde_json::json!({
        "action": "markets",
        "query": report.query,
        "country": report.country,
        "category": report.category,
        "sources": report.sources,
        "disclaimer": report.disclaimer,
        "supported_countries_count": supported_countries_count,
        "offline": report.offline,
        "warnings": report.warnings,
    });
    let summary = if report.sources.is_empty() {
        let mut lines = vec![format!(
            "markets: 0 source(s) across {supported_countries_count} countries"
        )];
        for w in &report.warnings {
            lines.push(format!("note: {w}"));
        }
        lines.push("tip: `markets` routes curated zero-key source catalogs by country/category/keyword (e.g. `bs markets --country US --category equities`).".to_string());
        lines.push(report.disclaimer.clone());
        lines.join("\n")
    } else {
        format!(
            "markets: {} source(s) across {supported_countries_count} countries\n{}",
            report.sources.len(),
            report.disclaimer
        )
    };
    print_json_or_pretty(&payload, as_json, &summary);
    Ok(())
}

/// Prints persisted `WatchStateStore` contents.
pub fn run_watch_status(state_file: Option<PathBuf>, as_json: bool) -> Result<()> {
    let store = WatchStateStore::new(state_file.unwrap_or_else(default_watch_state_path));
    let state = store.load().map_err(local_err)?;
    let summary = if state.items.is_empty() {
        format!("No watched items in {}.", store.path().display())
    } else {
        state
            .items
            .iter()
            .map(|(k, v)| {
                let price = v
                    .last_price_cents
                    .map(|p| format!("{p} {}", v.currency))
                    .unwrap_or_else(|| "n/a".to_string());
                format!("- {k}: last={price}, stock={:?}", v.last_stock)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    print_json_or_pretty(&state, as_json, &summary);
    Ok(())
}

fn empty_safety_report_payload(
    query: &str,
    raw_category: &str,
    parsed_cat: SafetyCategory,
) -> (serde_json::Value, String) {
    let report = bs_social::SafetyReport {
        query: query.to_string(),
        category: parsed_cat,
        items: Vec::new(),
        food_score: None,
        warnings: Vec::new(),
        elapsed_ms: 0,
        disclaimer: bs_social::SAFETY_DISCLAIMER.to_string(),
    };
    let mut val = serde_json::to_value(&report).unwrap_or_default();
    let mut md = report.format_markdown();
    if raw_category.trim().eq_ignore_ascii_case("auto") {
        val["category"] = serde_json::Value::String("auto".to_string());
        md = md.replacen("# Safety Report (all):", "# Safety Report (auto):", 1);
    }
    (val, md)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn prospects_invalid_mode_returns_config_error() {
        let err = run_prospects(
            "saas".to_string(),
            "bogus".to_string(),
            vec![],
            vec![],
            None,
            None,
            5,
            true,
        )
        .await
        .unwrap_err();
        assert!(matches!(err, BeastError::Config(_)));
    }

    #[tokio::test]
    async fn prospects_limit_zero_short_circuits() {
        run_prospects(
            "saas".to_string(),
            "b2b".to_string(),
            vec![],
            vec![],
            None,
            None,
            0,
            true,
        )
        .await
        .expect("prospects limit 0 should return Ok");
    }

    #[test]
    fn safety_limit_zero_preserves_auto_category() {
        let (val, md) = empty_safety_report_payload("peanut", "auto", SafetyCategory::All);
        assert_eq!(val["category"], "auto");
        assert!(md.starts_with("# Safety Report (auto): peanut"));
        assert_eq!(val["items"], serde_json::json!([]));
    }

    #[test]
    fn markets_invalid_category_returns_config_error() {
        let err = run_markets(
            Some("bnm".to_string()),
            Some("MY".to_string()),
            Some("bogus".to_string()),
            5,
            true,
            true,
        )
        .unwrap_err();
        assert!(matches!(err, BeastError::Config(_)));
        assert!(err.to_string().contains("unknown market category"));
    }

    #[test]
    fn markets_filters_limit_zero_and_offline_succeed() {
        run_markets(
            Some("bnm".to_string()),
            Some("MY".to_string()),
            Some("central-banks".to_string()),
            5,
            true,
            true,
        )
        .expect("markets offline filtered should succeed");
        run_markets(None, None, None, 0, false, true).expect("markets limit 0 should succeed");
    }
}
