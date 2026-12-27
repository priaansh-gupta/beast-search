#![forbid(unsafe_code)]
//! CLI command handlers for `bs academia` (`uni`, `scholarships`, `tests`, `visa`, `exchanges`).

use std::path::PathBuf;

use crate::wire::{build_services, print_json_or_pretty};
use bs_core::error::{BeastError, Result};
use bs_core::fs_atomic::atomic_write_with_backup;
use bs_social::academia::{
    EntranceTestQuery, ScholarshipProfile, ScholarshipQuery, UniversityQuery, compare_universities,
    export_academic_ics, list_regional_registries, list_student_visa_portals, lookup_student_visa,
    scholarships_to_calendar_events, search_entrance_tests, search_exchange_programs,
    search_scholarships, search_universities,
};

/// Executes `bs academia uni`.
pub async fn run_academia_uni(
    query: String,
    country: Option<String>,
    compare: bool,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    if !compare && limit == 0 {
        let res = bs_social::SocialSearchResponse::<bs_social::academia::UniversityItem> {
            query,
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        };
        print_json_or_pretty(&res, as_json, "");
        return Ok(());
    }
    let svc = build_services(false)?;
    if compare {
        let names: Vec<String> = query
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        let cmp = compare_universities(svc.fetcher.clone(), &names, country.as_deref(), None)
            .await
            .map_err(|e| BeastError::ExtractionFailed(e.to_string()))?;
        let summary = cmp
            .universities
            .iter()
            .enumerate()
            .map(|(i, u)| {
                format!(
                    "{}. {} ({}) — {} [{}]",
                    i + 1,
                    u.name,
                    u.country_code.as_deref().unwrap_or(""),
                    u.homepage.as_deref().unwrap_or(""),
                    u.source
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&cmp, as_json, &summary);
        return Ok(());
    }

    let mut uq = UniversityQuery::new(query);
    uq.country = country;
    uq.limit = limit.clamp(1, 50);
    let res = search_universities(svc.fetcher, uq)
        .await
        .map_err(|e| BeastError::ExtractionFailed(e.to_string()))?;
    let summary = res
        .items
        .iter()
        .enumerate()
        .map(|(i, u)| {
            format!(
                "{}. {} ({}) {}",
                i + 1,
                u.name,
                u.country_code.as_deref().unwrap_or(""),
                u.homepage.as_deref().unwrap_or("")
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    if !as_json {
        for w in &res.warnings {
            eprintln!("warn [academia:uni] {w:?}");
        }
    }
    print_json_or_pretty(&res, as_json, &summary);
    Ok(())
}

/// Executes `bs academia scholarships`.
#[allow(clippy::too_many_arguments)]
pub fn run_academia_scholarships(
    query: Option<String>,
    country: Option<String>,
    host_country: Option<String>,
    origin_country: Option<String>,
    level: Option<String>,
    field: Option<String>,
    ics_out: Option<PathBuf>,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    if limit == 0 {
        let res = bs_social::SocialSearchResponse::<bs_social::academia::ScoredScholarship> {
            query: query.unwrap_or_default(),
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        };
        print_json_or_pretty(&res, as_json, "");
        return Ok(());
    }
    let resolved_host = host_country.or(country);
    let mut sq = ScholarshipQuery {
        query,
        host_country: resolved_host.clone(),
        origin_country: origin_country.clone(),
        level: level.clone(),
        field: field.clone(),
        limit: limit.clamp(1, 50),
        ..Default::default()
    };
    if resolved_host.is_some() || origin_country.is_some() || level.is_some() || field.is_some() {
        sq.profile = Some(ScholarshipProfile {
            origin_country,
            target_level: level,
            preferred_countries: resolved_host.into_iter().collect(),
            fields: field.into_iter().collect(),
            ..Default::default()
        });
    }
    let res = search_scholarships(sq).map_err(|e| BeastError::ExtractionFailed(e.to_string()))?;
    if let Some(ref path) = ics_out {
        let records: Vec<_> = res.items.iter().map(|s| s.scholarship.clone()).collect();
        let events = scholarships_to_calendar_events(&records, 2026);
        let ics = export_academic_ics(&events, "Beast Search Scholarships");
        atomic_write_with_backup(path, &ics)?;
        if !as_json {
            println!(
                "wrote {} scholarship event(s) to {}",
                events.len(),
                path.display()
            );
        }
    }
    let summary = res
        .items
        .iter()
        .enumerate()
        .map(|(i, s)| {
            format!(
                "{}. [score={}] {} — {} ({})",
                i + 1,
                s.eligibility_score,
                s.scholarship.name,
                s.scholarship.provider,
                s.scholarship.source_url
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    print_json_or_pretty(&res, as_json, &summary);
    Ok(())
}

/// Executes `bs academia tests`.
pub async fn run_academia_tests(
    query: Option<String>,
    country: Option<String>,
    live_dates: bool,
    limit: usize,
    as_json: bool,
) -> Result<()> {
    if limit == 0 {
        let res = bs_social::SocialSearchResponse::<bs_social::academia::EntranceTestSearchItem> {
            query: query.unwrap_or_default(),
            items: Vec::new(),
            warnings: Vec::new(),
            elapsed_ms: 0,
            demand: None,
        };
        print_json_or_pretty(&res, as_json, "");
        return Ok(());
    }
    let svc = build_services(false)?;
    let tq = EntranceTestQuery {
        query,
        country,
        live_dates,
        limit: limit.clamp(1, 50),
        ..Default::default()
    };
    let res = search_entrance_tests(Some(svc.fetcher), tq)
        .await
        .map_err(|e| BeastError::ExtractionFailed(e.to_string()))?;
    let summary = res
        .items
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let live_note = t
                .live_dates
                .as_ref()
                .map(|l| format!(" [live={}]", l.status))
                .unwrap_or_default();
            format!(
                "{}. {} ({}) — {}{live_note}",
                i + 1,
                t.spec.name,
                t.spec.exam_body,
                t.spec.official_url
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    print_json_or_pretty(&res, as_json, &summary);
    Ok(())
}

/// Executes `bs academia visa`.
pub fn run_academia_visa(country: Option<String>, as_json: bool) -> Result<()> {
    if let Some(ref cc) = country {
        let record = lookup_student_visa(cc).ok_or_else(|| {
            BeastError::Config(format!(
                "no official student visa portal found for country '{cc}'"
            ))
        })?;
        let summary = format!(
            "{} ({}) — {} — {}",
            record.country_name, record.country_code, record.visa_name, record.official_url
        );
        print_json_or_pretty(&record, as_json, &summary);
    } else {
        let portals = list_student_visa_portals();
        let summary = portals
            .iter()
            .enumerate()
            .map(|(i, p)| {
                format!(
                    "{}. {} ({}) — {} ({})",
                    i + 1,
                    p.country_name,
                    p.country_code,
                    p.visa_name,
                    p.official_url
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&portals, as_json, &summary);
    }
    Ok(())
}

/// Executes `bs academia exchanges`.
pub fn run_academia_exchanges(
    query: Option<String>,
    region: Option<String>,
    level: Option<String>,
    registries: bool,
    as_json: bool,
) -> Result<()> {
    if registries {
        let regs = list_regional_registries(region.as_deref());
        let summary = regs
            .iter()
            .enumerate()
            .map(|(i, r)| format!("{}. [{}] {} — {}", i + 1, r.region, r.name, r.official_url))
            .collect::<Vec<_>>()
            .join("\n");
        print_json_or_pretty(&regs, as_json, &summary);
        return Ok(());
    }
    let items = search_exchange_programs(query.as_deref(), region.as_deref(), level.as_deref());
    let summary = if items.is_empty() {
        "No matching exchange programs found.".to_string()
    } else {
        items
            .iter()
            .enumerate()
            .map(|(i, e)| {
                format!(
                    "{}. [{}] {} — {} ({})",
                    i + 1,
                    e.region,
                    e.name,
                    e.provider,
                    e.official_url
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    print_json_or_pretty(&items, as_json, &summary);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn academia_scholarships_limit_zero_short_circuits() {
        run_academia_scholarships(
            Some("stem".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            0,
            true,
        )
        .expect("scholarships limit 0 should return Ok");
    }

    #[tokio::test]
    async fn academia_tests_limit_zero_short_circuits() {
        run_academia_tests(Some("sat".to_string()), None, false, 0, true)
            .await
            .expect("tests limit 0 should return Ok");
    }
}
