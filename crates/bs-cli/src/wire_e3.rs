#![forbid(unsafe_code)]
//! CLI command handlers for Wave E/F domains: `bs communities`, `bs music`, `bs sponsors`, `bs investors`, `bs visas`, `bs shop`, and `bs deals`.

use bs_core::compact::delimit_untrusted;
use bs_core::error::{BeastError, Result};
use bs_core::error_envelope::{ErrorEnvelope, did_you_mean};
use bs_social::{
    CommunitiesQuery, CommunityPlatform, DealCategory, DealsQuery, InvestorQuery, MusicKind,
    MusicQuery, ShopKind, ShopQuery, SocialService, SponsorsQuery, VisaLookupQuery, VisaType,
};
use serde::Serialize;

use crate::normalize::normalize_query;
use crate::wire::{build_services, print_cli_text, print_json_or_pretty};

fn social_err(err: impl std::fmt::Display) -> BeastError {
    BeastError::ExtractionFailed(err.to_string())
}

/// Executes `bs communities <QUERY>`.
pub async fn run_communities(
    query: String,
    platforms: Vec<String>,
    persona: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let norm = normalize_query(&query);
    if !as_json && !norm.changes.is_empty() {
        eprintln!(
            "note [communities] normalized query: '{}' -> '{}' ({})",
            norm.original,
            norm.normalized,
            norm.changes.join(", ")
        );
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let mut cq = CommunitiesQuery::new(norm.normalized);
    cq.persona = persona;
    cq.limit = limit.min(100);
    if !platforms.is_empty() {
        let mut parsed = Vec::new();
        for p in &platforms {
            let trimmed = p.trim();
            if !trimmed.is_empty() {
                let plat: CommunityPlatform = trimmed.parse().map_err(social_err)?;
                parsed.push(plat);
            }
        }
        cq.platforms = parsed;
    }
    let report = social.communities(cq).await.map_err(social_err)?;
    let summary = if report.hits.is_empty() {
        "No matching communities found.".to_string()
    } else {
        report
            .hits
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let counts = match (h.member_count, h.online_count) {
                    (Some(m), Some(o)) => format!(" [{o}/{m} online]"),
                    (Some(m), None) => format!(" [{m} members]"),
                    _ => String::new(),
                };
                format!(
                    "{}. [{}] {}{} — {} ({})",
                    i + 1,
                    h.platform.as_str(),
                    h.community,
                    counts,
                    h.url,
                    h.activity_hint
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    if !as_json {
        for w in &report.warnings {
            eprintln!("warn [communities] {w}");
        }
    }
    print_json_or_pretty(&report, as_json, &summary);
    Ok(())
}

/// Executes `bs music <QUERY>`.
#[allow(clippy::too_many_arguments)]
pub async fn run_music(
    query: String,
    kind: String,
    source: Option<String>,
    artist: Option<String>,
    license_type: Option<String>,
    audio_source: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let norm = normalize_query(&query);
    let parsed_kind = kind.parse::<MusicKind>().map_err(social_err)?;
    if limit == 0 {
        let report = bs_social::music::MusicReport::new(norm.normalized, parsed_kind);
        print_json_or_pretty(&report, as_json, "No matching music results found.");
        return Ok(());
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let mut mq = MusicQuery::new(norm.normalized);
    mq.kind = parsed_kind;
    mq.source = source;
    mq.artist = artist;
    mq.license_type = license_type;
    mq.audio_source = audio_source;
    mq.limit = limit.clamp(1, 50);
    let mut report = social.music(mq).await.map_err(social_err)?;
    report.items.truncate(limit);
    report.stations.truncate(limit);
    report.lyrics.truncate(limit);
    report.covers.truncate(limit);
    let mut lines: Vec<String> = Vec::new();
    for (i, item) in report.items.iter().enumerate() {
        let artist_str = item
            .artist
            .as_deref()
            .map(|a| format!(" — {a}"))
            .unwrap_or_default();
        let url_str = if !item.url.is_empty() {
            item.url.as_str()
        } else {
            item.audio_url.as_deref().unwrap_or("")
        };
        lines.push(format!(
            "{}. [{}] {}{} {}",
            i + 1,
            item.source,
            item.title,
            artist_str,
            url_str
        ));
    }
    for (i, st) in report.stations.iter().enumerate() {
        lines.push(format!(
            "{}. [radio] {} ({}) — {}",
            i + 1,
            st.name,
            st.country_code.as_deref().unwrap_or(""),
            st.url_resolved.as_deref().unwrap_or(&st.url)
        ));
    }
    for (i, lyr) in report.lyrics.iter().enumerate() {
        let snippet = lyr
            .plain_lyrics
            .as_deref()
            .unwrap_or("")
            .lines()
            .take(2)
            .collect::<Vec<_>>()
            .join(" / ");
        lines.push(format!(
            "{}. [lyrics] {} — {}: {}",
            i + 1,
            lyr.track_name,
            lyr.artist_name,
            snippet
        ));
    }
    let summary = if lines.is_empty() {
        "No matching music results found.".to_string()
    } else {
        lines.join("\n")
    };
    if !as_json {
        for attr in &report.attributions {
            eprintln!("attribution [music] {attr}");
        }
        for w in &report.warnings {
            eprintln!("warn [music] {w:?}");
        }
    }
    print_json_or_pretty(&report, as_json, &summary);
    Ok(())
}

/// Executes `bs sponsors <QUERY>`.
pub async fn run_sponsors(
    query: String,
    handle: Option<String>,
    url: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let norm = normalize_query(&query);
    if limit == 0 {
        let report = bs_social::SponsorsReport {
            query: norm.normalized,
            hits: Vec::new(),
            press_queries: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
        };
        print_json_or_pretty(&report, as_json, "No direct sponsor hits found.");
        return Ok(());
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let mut sq = SponsorsQuery::new(norm.normalized);
    if let Some(h) = handle {
        let clean = h.trim().trim_start_matches('@').to_string();
        if !clean.is_empty() {
            sq.opencollective_slug = Some(clean.clone());
            sq.github_handles.push(clean);
        }
    }
    if let Some(u) = url {
        let clean = u.trim().to_string();
        if !clean.is_empty() {
            sq.event_urls.push(clean);
        }
    }
    sq.limit = limit.clamp(1, 100);
    let report = social.sponsors(sq).await.map_err(social_err)?;
    let summary = if report.hits.is_empty() {
        format!(
            "No direct sponsor hits found. Press/CFP queries:\n{}",
            report.press_queries.join("\n")
        )
    } else {
        report
            .hits
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let amt = h
                    .amount_if_public
                    .as_deref()
                    .map(|a| format!(" [{a}]"))
                    .unwrap_or_default();
                format!(
                    "{}. [{}] {} -> {}{} ({})",
                    i + 1,
                    h.source.as_str(),
                    h.sponsor_name,
                    h.sponsored_entity,
                    amt,
                    h.evidence_url
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    if !as_json {
        for w in &report.warnings {
            eprintln!("warn [sponsors] {w:?}");
        }
    }
    print_json_or_pretty(&report, as_json, &summary);
    Ok(())
}

/// Executes `bs investors <QUERY>`.
pub async fn run_investors(
    query: String,
    stage: Option<String>,
    sector: Option<String>,
    geo: Option<String>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    let norm = normalize_query(&query);
    if limit == 0 {
        let report = bs_social::InvestorsReport {
            query: norm.normalized,
            hits: Vec::new(),
            directory_links: Vec::new(),
            iard_fallback_url: "https://adviserinfo.sec.gov/".to_string(),
            warnings: Vec::new(),
            elapsed_ms: 0,
        };
        print_json_or_pretty(&report, as_json, "No direct investor hits found.");
        return Ok(());
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let mut iq = InvestorQuery::new(norm.normalized);
    iq.stage = stage;
    iq.sector = sector;
    iq.geo = geo;
    iq.limit = limit.clamp(1, 100);
    let report = social.investors(iq).await.map_err(social_err)?;
    let summary = if report.hits.is_empty() {
        let links = report
            .directory_links
            .iter()
            .enumerate()
            .map(|(i, l)| format!("{}. [{}] {} — {}", i + 1, l.source.as_str(), l.name, l.url))
            .collect::<Vec<_>>()
            .join("\n");
        format!(
            "No direct investor hits found.\nIARD Form ADV: {}\n{links}",
            report.iard_fallback_url
        )
    } else {
        report
            .hits
            .iter()
            .enumerate()
            .map(|(i, h)| {
                let stage_s = if h.stage.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", h.stage)
                };
                let geo_s = if h.geo.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", h.geo)
                };
                format!(
                    "{}. [{}] {}{}{} — {}",
                    i + 1,
                    h.source.as_str(),
                    h.name,
                    stage_s,
                    geo_s,
                    h.evidence_url
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    if !as_json {
        for w in &report.warnings {
            eprintln!("warn [investors] {w:?}");
        }
    }
    print_json_or_pretty(&report, as_json, &summary);
    Ok(())
}

/// Executes `bs visas --country <ISO2>`.
pub async fn run_visas(
    country: String,
    visa_type: Option<String>,
    live: bool,
    as_json: bool,
) -> Result<()> {
    let parsed_type = match visa_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(raw.parse::<VisaType>().map_err(social_err)?),
        None => None,
    };
    let mut query = VisaLookupQuery::new(country);
    query.visa_type = parsed_type;
    query.fetch_live = live;
    let report = if live {
        let svc = build_services(false)?;
        let social = SocialService::new(svc.fetcher);
        social.visas(query).await.map_err(social_err)?
    } else {
        bs_social::search_visas(None, query)
            .await
            .map_err(social_err)?
    };
    let mut lines = vec![format!(
        "Official Visa Portals — {} ({})",
        report.country_name, report.country_iso2
    )];
    for p in &report.portals {
        let pathway_tag = if p.has_pathway { "" } else { " [NO PATHWAY]" };
        lines.push(format!(
            "- [{}]{} {} — {}",
            p.visa_type.as_str(),
            pathway_tag,
            p.program_name,
            p.official_url
        ));
    }
    if !report.live_summaries.is_empty() {
        lines.push("Live summaries:".to_string());
        for s in &report.live_summaries {
            lines.push(format!(
                "- [{}] {} — {}",
                s.status,
                s.title.as_deref().unwrap_or(s.official_url.as_str()),
                s.official_url
            ));
        }
    }
    if !as_json {
        for w in &report.warnings {
            eprintln!("warn [visas] {w:?}");
        }
        eprintln!("note [visas] {}", report.disclaimer);
    }
    print_json_or_pretty(&report, as_json, &lines.join("\n"));
    Ok(())
}

const VALID_SHOP_KINDS: &[&str] = &["product", "barcode", "flights", "trains"];
const VALID_DEAL_CATEGORIES: &[&str] = &[
    "general",
    "tech",
    "games",
    "groceries",
    "travel",
    "student",
    "tickets",
];

fn print_wrapped_json_or_pretty<T: Serialize>(
    value: &T,
    as_json: bool,
    wrap_untrusted: bool,
    source_label: &str,
    summary: &str,
) {
    if as_json {
        if wrap_untrusted {
            let json_str =
                crate::wire::render_json_with_budget(value, crate::wire::current_max_chars());
            println!("{}", delimit_untrusted(source_label, &json_str));
        } else {
            print_json_or_pretty(value, true, "");
        }
    } else if wrap_untrusted {
        print_cli_text(&delimit_untrusted(source_label, summary));
    } else {
        print_cli_text(summary);
    }
}

/// Parses `--kind` for `bs shop`, returning a self-healing JSON `ErrorEnvelope` on invalid input.
pub fn parse_shop_kind_or_envelope(raw: &str) -> Result<ShopKind> {
    raw.parse::<ShopKind>().map_err(|_| {
        let norm = raw.trim().to_ascii_lowercase();
        let suggestions = did_you_mean(&norm, VALID_SHOP_KINDS, 3, 3);
        let hint = format!("Allowed values: {}.", VALID_SHOP_KINDS.join(", "));
        let env = ErrorEnvelope::new(
            "INVALID_VALUE",
            format!("Invalid value '{raw}' for --kind"),
            false,
            hint,
        )
        .with_field("kind")
        .with_did_you_mean(suggestions)
        .with_retry_example("bs shop \"oat milk\" --kind product --limit 10")
        .with_exit_code(2);
        BeastError::Config(env.to_json_string())
    })
}

/// Parses `--category` for `bs deals`, returning a self-healing JSON `ErrorEnvelope` on invalid input.
pub fn parse_deal_category_or_envelope(raw: &str) -> Result<DealCategory> {
    raw.parse::<DealCategory>().map_err(|_| {
        let norm = raw.trim().to_ascii_lowercase();
        let suggestions = did_you_mean(&norm, VALID_DEAL_CATEGORIES, 3, 3);
        let hint = format!("Allowed values: {}.", VALID_DEAL_CATEGORIES.join(", "));
        let env = ErrorEnvelope::new(
            "INVALID_VALUE",
            format!("Invalid value '{raw}' for --category"),
            false,
            hint,
        )
        .with_field("category")
        .with_did_you_mean(suggestions)
        .with_retry_example("bs deals \"laptop\" --category tech --limit 10")
        .with_exit_code(2);
        BeastError::Config(env.to_json_string())
    })
}

/// Executes `bs shop <QUERY>`.
#[allow(clippy::too_many_arguments)]
pub async fn run_shop(
    query: String,
    kind: String,
    country: Option<String>,
    currency: Option<String>,
    limit: usize,
    wrap_untrusted: bool,
    as_json: bool,
) -> Result<()> {
    let parsed_kind = parse_shop_kind_or_envelope(&kind)?;
    let norm = normalize_query(&query);
    if !as_json && !norm.changes.is_empty() {
        eprintln!(
            "note [shop] normalized query: '{}' -> '{}' ({})",
            norm.original,
            norm.normalized,
            norm.changes.join(", ")
        );
    }
    if limit == 0 {
        let report = bs_social::ShopReport {
            query: norm.normalized,
            currency,
            fx_used: None,
            products: Vec::new(),
            prices: Vec::new(),
            wikidata_matches: Vec::new(),
            comparison_links: Vec::new(),
            diagnostics: Vec::new(),
            warnings: Vec::new(),
        };
        print_wrapped_json_or_pretty(
            &report,
            as_json,
            wrap_untrusted,
            "bs shop",
            "No matching shopping results found.",
        );
        return Ok(());
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let mut sq = ShopQuery::new(norm.normalized, parsed_kind).with_limit(limit);
    if let Some(cc) = country {
        sq = sq.with_country(cc);
    }
    if let Some(cur) = currency {
        sq = sq.with_currency(cur);
    }
    let report = social.shop(sq).await.map_err(social_err)?;
    let mut lines: Vec<String> = Vec::new();
    for (i, p) in report.products.iter().enumerate() {
        let code = p
            .code
            .as_deref()
            .map(|c| format!(" [{c}]"))
            .unwrap_or_default();
        let brand = p
            .brands
            .as_deref()
            .map(|b| format!(" — {b}"))
            .unwrap_or_default();
        let url = p.url.as_deref().unwrap_or(p.source_url.as_str());
        lines.push(format!(
            "{}. [{}]{} {}{} {}",
            i + 1,
            p.source_db,
            code,
            p.name,
            brand,
            url
        ));
    }
    for (i, pr) in report.prices.iter().enumerate() {
        let converted = match (pr.converted_price, pr.converted_currency.as_deref()) {
            (Some(v), Some(c)) => format!(" (~{v:.2} {c})"),
            _ => String::new(),
        };
        let label = pr
            .product_name
            .as_deref()
            .or(pr.product_code.as_deref())
            .unwrap_or("item");
        lines.push(format!(
            "{}. [price] {} — {:.2} {}{}",
            i + 1,
            label,
            pr.price,
            pr.currency,
            converted
        ));
    }
    for (i, w) in report.wikidata_matches.iter().enumerate() {
        lines.push(format!(
            "{}. [wikidata] {} (GTIN {}) — {}",
            i + 1,
            w.label.as_deref().unwrap_or("entity"),
            w.gtin,
            w.item_uri
        ));
    }
    for (i, link) in report.comparison_links.iter().enumerate() {
        lines.push(format!(
            "{}. [{}] {} — {} ({})",
            i + 1,
            link.source_type,
            link.label,
            link.url,
            link.provider
        ));
    }
    for d in &report.diagnostics {
        lines.push(format!(
            "[{}] {} ({}): {} — {}",
            d.status, d.marketplace, d.host, d.reason, d.hint
        ));
    }
    let summary = if lines.is_empty() {
        "No matching shopping results found.".to_string()
    } else {
        lines.join("\n")
    };
    if !as_json {
        for w in &report.warnings {
            eprintln!("warn [shop] {w}");
        }
    }
    print_wrapped_json_or_pretty(&report, as_json, wrap_untrusted, "bs shop", &summary);
    Ok(())
}

/// Executes `bs deals [QUERY]`.
#[allow(clippy::too_many_arguments)]
pub async fn run_deals(
    query: Option<String>,
    category: String,
    region: Option<String>,
    limit: usize,
    wrap_untrusted: bool,
    as_json: bool,
) -> Result<()> {
    let parsed_cat = parse_deal_category_or_envelope(&category)?;
    let query_text = query
        .map(|q| normalize_query(&q).normalized)
        .unwrap_or_default();
    if limit == 0 {
        let report = bs_social::DealsReport {
            query: query_text,
            category: parsed_cat,
            region,
            deals: Vec::new(),
            official_offer_urls: Vec::new(),
            reddit_subreddits: Vec::new(),
            blocked_count: 0,
            warnings: Vec::new(),
        };
        print_wrapped_json_or_pretty(
            &report,
            as_json,
            wrap_untrusted,
            "bs deals",
            "No matching deals found.",
        );
        return Ok(());
    }
    let svc = build_services(false)?;
    let social = SocialService::new(svc.fetcher);
    let mut dq = DealsQuery::new(query_text, parsed_cat).with_limit(limit);
    if let Some(reg) = region {
        dq = dq.with_region(reg);
    }
    let report = social.deals(dq).await.map_err(social_err)?;
    let mut lines: Vec<String> = Vec::new();
    for (i, item) in report.deals.iter().enumerate() {
        let code_str = item
            .code
            .as_deref()
            .map(|c| format!(" [code: {c}]"))
            .unwrap_or_default();
        lines.push(format!(
            "{}. [{}] {} — {} ({}){} {}",
            i + 1,
            item.verified_status.as_str(),
            item.title,
            item.discount_summary,
            item.merchant,
            code_str,
            item.source_url
        ));
    }
    if !report.official_offer_urls.is_empty() {
        lines.push("Official offer pages:".to_string());
        for u in &report.official_offer_urls {
            lines.push(format!("- {u}"));
        }
    }
    let summary = if lines.is_empty() {
        "No matching deals found.".to_string()
    } else {
        lines.join("\n")
    };
    if !as_json {
        if report.blocked_count > 0 {
            eprintln!(
                "note [deals] blocked {} coupon-farm result(s)",
                report.blocked_count
            );
        }
        for w in &report.warnings {
            eprintln!("warn [deals] {w}");
        }
    }
    print_wrapped_json_or_pretty(&report, as_json, wrap_untrusted, "bs deals", &summary);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_shop_kind_emits_error_envelope() {
        let err = parse_shop_kind_or_envelope("prodct").unwrap_err();
        let BeastError::Config(raw_json) = err else {
            panic!("expected BeastError::Config, got {err:?}");
        };
        let val: serde_json::Value = serde_json::from_str(&raw_json).expect("json error envelope");
        assert_eq!(val["error"]["code"], "INVALID_VALUE");
        assert_eq!(val["error"]["field"], "kind");
        assert_eq!(val["error"]["did_you_mean"][0], "product");
    }

    #[test]
    fn invalid_deal_category_emits_error_envelope() {
        let err = parse_deal_category_or_envelope("tche").unwrap_err();
        let BeastError::Config(raw_json) = err else {
            panic!("expected BeastError::Config, got {err:?}");
        };
        let val: serde_json::Value = serde_json::from_str(&raw_json).expect("json error envelope");
        assert_eq!(val["error"]["code"], "INVALID_VALUE");
        assert_eq!(val["error"]["field"], "category");
        assert_eq!(val["error"]["did_you_mean"][0], "tech");
    }

    #[tokio::test]
    async fn shop_and_sponsors_limit_zero_short_circuit() {
        run_shop(
            "laptop".to_string(),
            "product".to_string(),
            None,
            None,
            0,
            false,
            true,
        )
        .await
        .expect("shop limit 0 should return Ok");
        run_sponsors("rust".to_string(), None, None, 0, true)
            .await
            .expect("sponsors limit 0 should return Ok");
    }
}
