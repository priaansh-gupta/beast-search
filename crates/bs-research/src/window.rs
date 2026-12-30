#![forbid(unsafe_code)]
//! Custom research time windows, explicit date ranges, historical slices, and source filters.
//!
//! Uses pure safe Rust Gregorian calendar arithmetic with zero external date crates.

use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::types::{ResearchDocument, ResearchError, ResearchResult};

/// Default research sources when no explicit filter is configured.
pub const DEFAULT_RESEARCH_SOURCES: &[ResearchSource] =
    &[ResearchSource::Web, ResearchSource::Arxiv];

/// Supported research source selectors for `--sources` / `sources` CSV filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ResearchSource {
    /// General meta web search.
    Web,
    /// Hacker News Algolia discussions and submissions.
    Hn,
    /// Reddit community posts and discussions.
    Reddit,
    /// Academic literature (arXiv / Europe PMC / OpenAlex).
    Arxiv,
    /// Tech & world news feeds (Google News, Lobsters, Dev.to).
    News,
    /// Prediction market events (Polymarket public search API).
    Polymarket,
}

impl ResearchSource {
    /// Stable lowercase identifier for this source.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Web => "web",
            Self::Hn => "hn",
            Self::Reddit => "reddit",
            Self::Arxiv => "arxiv",
            Self::News => "news",
            Self::Polymarket => "polymarket",
        }
    }

    /// Parses a single source name (case-insensitive).
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "web" => Some(Self::Web),
            "hn" | "hackernews" | "hacker_news" => Some(Self::Hn),
            "reddit" => Some(Self::Reddit),
            "arxiv" | "academic" | "papers" => Some(Self::Arxiv),
            "news" => Some(Self::News),
            "polymarket" | "markets" => Some(Self::Polymarket),
            _ => None,
        }
    }

    /// Parses a comma-separated source filter list (e.g. `"web,hn,reddit,arxiv,news,polymarket"`).
    ///
    /// Deduplicates while preserving order. Returns an error on unknown source names.
    pub fn parse_csv(raw: &str) -> ResearchResult<Vec<Self>> {
        let mut out = Vec::new();
        for part in raw.split(',') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            let src = Self::parse(trimmed).ok_or_else(|| {
                ResearchError::InvalidFilter(format!(
                    "unknown source '{trimmed}' (expected web,hn,reddit,arxiv,news,polymarket)"
                ))
            })?;
            if !out.contains(&src) {
                out.push(src);
            }
        }
        Ok(out)
    }
}

/// Pure Gregorian calendar date (`YYYY-MM-DD`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct CivilDate {
    /// Four-digit proleptic Gregorian year.
    pub year: i32,
    /// Month in `1..=12`.
    pub month: u8,
    /// Day of month in `1..=31`.
    pub day: u8,
}

impl CivilDate {
    /// Constructs and validates a [`CivilDate`].
    #[must_use]
    pub fn new(year: i32, month: u8, day: u8) -> Option<Self> {
        if !(1..=12).contains(&month) || day == 0 {
            return None;
        }
        let max_day = days_in_month(year, month);
        if day > max_day {
            return None;
        }
        Some(Self { year, month, day })
    }

    /// Parses an ISO `YYYY-MM-DD` string (ignores trailing time components if present).
    #[must_use]
    pub fn parse_ymd(raw: &str) -> Option<Self> {
        let s = raw.trim();
        let date_part = s.get(0..10)?;
        let bytes = date_part.as_bytes();
        if bytes.get(4) != Some(&b'-') || bytes.get(7) != Some(&b'-') {
            return None;
        }
        let year = date_part.get(0..4)?.parse::<i32>().ok()?;
        let month = date_part.get(5..7)?.parse::<u8>().ok()?;
        let day = date_part.get(8..10)?.parse::<u8>().ok()?;
        Self::new(year, month, day)
    }

    /// Returns the current UTC date from system clock (falling back to 2026-01-01 if clock fails).
    #[must_use]
    pub fn today_utc() -> Self {
        let secs = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let days = secs.div_euclid(86_400);
        if secs <= 0 {
            return Self {
                year: 2026,
                month: 1,
                day: 1,
            };
        }
        civil_from_days(days)
    }

    /// Formats this date as `YYYY-MM-DD`.
    #[must_use]
    pub fn format_ymd(self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    /// Converts this date to days since Unix epoch (`1970-01-01`).
    #[must_use]
    pub fn to_days(self) -> i64 {
        days_from_civil(self.year, self.month, self.day)
    }

    /// Subtracts a parsed [`DurationSpec`] from this date.
    #[must_use]
    pub fn subtract(self, dur: DurationSpec) -> Self {
        match dur.unit {
            DurationUnit::Hours => {
                let whole_days = i64::from(dur.value.div_ceil(24));
                civil_from_days(self.to_days().saturating_sub(whole_days))
            }
            DurationUnit::Days => {
                civil_from_days(self.to_days().saturating_sub(i64::from(dur.value)))
            }
            DurationUnit::Weeks => {
                let days = i64::from(dur.value).saturating_mul(7);
                civil_from_days(self.to_days().saturating_sub(days))
            }
            DurationUnit::Months => subtract_months(self, dur.value),
            DurationUnit::Years => subtract_months(self, dur.value.saturating_mul(12)),
        }
    }
}

impl std::fmt::Display for CivilDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.format_ymd())
    }
}

/// Unit component of a flexible duration expression (`24h`, `7d`, `2w`, `18m`, `4y`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurationUnit {
    /// Hours (`h`).
    Hours,
    /// Days (`d`).
    Days,
    /// Weeks (`w`).
    Weeks,
    /// Months (`m` / `mo`).
    Months,
    /// Years (`y` / `yr`).
    Years,
}

/// Parsed duration value and unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DurationSpec {
    /// Positive magnitude.
    pub value: u32,
    /// Unit (`h`, `d`, `w`, `m`, `y`).
    pub unit: DurationUnit,
}

impl DurationSpec {
    /// Parses presets (`24h`, `1d`, `7d`, `30d`, `3m`, `6m`, `1y`, `5y`) and flexible durations
    /// (`2w`, `18m`, `4y`, `48h`, `10d`, `3mo`, `2yr`). Returns `Ok(None)` for `"all"`.
    pub fn parse(raw: &str) -> ResearchResult<Option<Self>> {
        let s = raw.trim().to_ascii_lowercase();
        if s.is_empty() || s == "all" {
            return Ok(None);
        }
        let digit_end = s.bytes().take_while(u8::is_ascii_digit).count();
        if digit_end == 0 {
            return Err(ResearchError::InvalidFilter(format!(
                "invalid duration '{raw}' (expected e.g. 24h, 7d, 2w, 3m, 18m, 1y, 5y, all)"
            )));
        }
        let num_str = &s[..digit_end];
        let unit_str = s[digit_end..].trim();
        let value = num_str.parse::<u32>().map_err(|_| {
            ResearchError::InvalidFilter(format!("duration magnitude out of range: '{raw}'"))
        })?;
        if value == 0 {
            return Err(ResearchError::InvalidFilter(format!(
                "duration must be greater than zero: '{raw}'"
            )));
        }
        let unit = match unit_str {
            "h" | "hr" | "hrs" | "hour" | "hours" => DurationUnit::Hours,
            "d" | "day" | "days" => DurationUnit::Days,
            "w" | "wk" | "wks" | "week" | "weeks" => DurationUnit::Weeks,
            "m" | "mo" | "mos" | "month" | "months" => DurationUnit::Months,
            "y" | "yr" | "yrs" | "year" | "years" => DurationUnit::Years,
            _ => {
                return Err(ResearchError::InvalidFilter(format!(
                    "unsupported duration unit in '{raw}' (expected h, d, w, m, y)"
                )));
            }
        };
        Ok(Some(Self { value, unit }))
    }

    /// Formats this duration back to compact canonical form (e.g. `"24h"`, `"18m"`, `"4y"`).
    #[must_use]
    pub fn as_compact(&self) -> String {
        let suffix = match self.unit {
            DurationUnit::Hours => "h",
            DurationUnit::Days => "d",
            DurationUnit::Weeks => "w",
            DurationUnit::Months => "m",
            DurationUnit::Years => "y",
        };
        format!("{}{suffix}", self.value)
    }

    /// Approximate duration in days (used for search provider window mapping).
    #[must_use]
    pub const fn approx_days(self) -> u32 {
        match self.unit {
            DurationUnit::Hours => self.value.div_ceil(24),
            DurationUnit::Days => self.value,
            DurationUnit::Weeks => self.value.saturating_mul(7),
            DurationUnit::Months => self.value.saturating_mul(30),
            DurationUnit::Years => self.value.saturating_mul(365),
        }
    }
}

/// Resolved inclusive date range produced by [`TimeFilter::resolve`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DateRange {
    /// Inclusive lower bound.
    pub from: Option<CivilDate>,
    /// Inclusive upper bound.
    pub to: Option<CivilDate>,
    /// Human-readable label (e.g. `"window:30d (2026-11-20..2026-12-20)"`).
    pub label: String,
}

impl DateRange {
    /// Evaluates whether a document's optional date string or year falls inside this range.
    #[must_use]
    pub fn matches_doc(
        &self,
        published_date: Option<&str>,
        published_year: Option<u16>,
    ) -> DateMatch {
        if let Some(date_str) = published_date
            && let Some(date) = CivilDate::parse_ymd(date_str)
        {
            let above_from = self.from.is_none_or(|f| date >= f);
            let below_to = self.to.is_none_or(|t| date <= t);
            return if above_from && below_to {
                DateMatch::InRange
            } else {
                DateMatch::OutOfRange
            };
        }
        if let Some(yr) = published_year {
            let y = i32::from(yr);
            let above_from = self.from.is_none_or(|f| y >= f.year);
            let below_to = self.to.is_none_or(|t| y <= t.year);
            return if above_from && below_to {
                DateMatch::InRange
            } else {
                DateMatch::OutOfRange
            };
        }
        DateMatch::Undated
    }

    /// Maps the range span to a coarse Reddit time bucket (`hour`/`day`/`week`/`month`/`year`/`all`).
    #[must_use]
    pub fn reddit_time_hint(&self) -> &'static str {
        match (self.from, self.to) {
            (Some(from), Some(to)) => {
                let days = to.to_days().saturating_sub(from.to_days());
                if days <= 1 {
                    "day"
                } else if days <= 7 {
                    "week"
                } else if days <= 31 {
                    "month"
                } else if days <= 366 {
                    "year"
                } else {
                    "all"
                }
            }
            _ => "all",
        }
    }
}

/// Classification of a document's date against an active [`DateRange`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateMatch {
    /// Document date falls within the active range.
    InRange,
    /// Document date is known and falls outside the active range.
    OutOfRange,
    /// Document has no extractable publication date (tagged `[undated]`).
    Undated,
}

/// Optional research time filter supporting presets/flexible windows, explicit ranges,
/// and historical slices (`ago` + `span`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimeFilter {
    /// Relative window preset or flexible duration (`24h`/`1d`, `7d`, `30d`, `3m`, `6m`, `1y`, `5y`, `all`, `2w`, `18m`, `4y`).
    #[serde(default)]
    pub window: Option<String>,
    /// Explicit inclusive start date (`YYYY-MM-DD`).
    #[serde(default)]
    pub from: Option<String>,
    /// Explicit inclusive end date (`YYYY-MM-DD`).
    #[serde(default)]
    pub to: Option<String>,
    /// Historical slice anchor offset backwards from reference date (e.g. `"2y"`).
    #[serde(default)]
    pub ago: Option<String>,
    /// Historical slice duration window backwards from the `ago` anchor (e.g. `"3m"`).
    #[serde(default)]
    pub span: Option<String>,
}

impl TimeFilter {
    /// Creates a preset or flexible relative window filter.
    #[must_use]
    pub fn window(spec: impl Into<String>) -> Self {
        Self {
            window: Some(spec.into()),
            ..Default::default()
        }
    }

    /// Creates an explicit inclusive `YYYY-MM-DD` range filter.
    #[must_use]
    pub fn range(from: Option<impl Into<String>>, to: Option<impl Into<String>>) -> Self {
        Self {
            from: from.map(Into::into),
            to: to.map(Into::into),
            ..Default::default()
        }
    }

    /// Creates a historical slice ending `ago` before today and spanning `span` earlier.
    #[must_use]
    pub fn historical_slice(ago: impl Into<String>, span: impl Into<String>) -> Self {
        Self {
            ago: Some(ago.into()),
            span: Some(span.into()),
            ..Default::default()
        }
    }

    /// Returns `true` when any non-`"all"` time constraint is configured.
    #[must_use]
    pub fn is_active(&self) -> bool {
        let win_active = self.window.as_deref().is_some_and(|w| {
            let t = w.trim();
            !t.is_empty() && !t.eq_ignore_ascii_case("all")
        });
        win_active
            || self.from.as_deref().is_some_and(|s| !s.trim().is_empty())
            || self.to.as_deref().is_some_and(|s| !s.trim().is_empty())
            || self.ago.as_deref().is_some_and(|s| !s.trim().is_empty())
            || self.span.as_deref().is_some_and(|s| !s.trim().is_empty())
    }

    /// Resolves this filter into a concrete inclusive [`DateRange`] relative to `reference_date`.
    ///
    /// Precedence:
    /// 1. Explicit `from` / `to`
    /// 2. Historical slice (`ago` + `span`)
    /// 3. Relative `window`
    pub fn resolve(&self, reference_date: CivilDate) -> ResearchResult<Option<DateRange>> {
        let has_from = self.from.as_deref().is_some_and(|s| !s.trim().is_empty());
        let has_to = self.to.as_deref().is_some_and(|s| !s.trim().is_empty());
        if has_from || has_to {
            let from = self
                .from
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| {
                    CivilDate::parse_ymd(s).ok_or_else(|| {
                        ResearchError::InvalidFilter(format!(
                            "invalid 'from' date '{s}' (expected YYYY-MM-DD)"
                        ))
                    })
                })
                .transpose()?;
            let to = self
                .to
                .as_deref()
                .filter(|s| !s.trim().is_empty())
                .map(|s| {
                    CivilDate::parse_ymd(s).ok_or_else(|| {
                        ResearchError::InvalidFilter(format!(
                            "invalid 'to' date '{s}' (expected YYYY-MM-DD)"
                        ))
                    })
                })
                .transpose()?;
            if let (Some(f), Some(t)) = (from, to)
                && f > t
            {
                return Err(ResearchError::InvalidFilter(format!(
                    "'from' date ({f}) must not be after 'to' date ({t})"
                )));
            }
            let label = match (from, to) {
                (Some(f), Some(t)) => format!("range:{f}..{t}"),
                (Some(f), None) => format!("from:{f}"),
                (None, Some(t)) => format!("to:{t}"),
                (None, None) => unreachable!(),
            };
            return Ok(Some(DateRange { from, to, label }));
        }

        let has_ago = self.ago.as_deref().is_some_and(|s| !s.trim().is_empty());
        let has_span = self.span.as_deref().is_some_and(|s| !s.trim().is_empty());
        if has_ago || has_span {
            let ago_str = self.ago.as_deref().unwrap_or("").trim();
            let span_str = self.span.as_deref().unwrap_or("").trim();
            if ago_str.is_empty() || span_str.is_empty() {
                return Err(ResearchError::InvalidFilter(
                    "historical slice requires both 'ago' and 'span' (e.g. ago='2y', span='3m')"
                        .to_string(),
                ));
            }
            let ago_dur = DurationSpec::parse(ago_str)?.ok_or_else(|| {
                ResearchError::InvalidFilter(format!(
                    "'ago' must be a positive duration, not '{ago_str}'"
                ))
            })?;
            let span_dur = DurationSpec::parse(span_str)?.ok_or_else(|| {
                ResearchError::InvalidFilter(format!(
                    "'span' must be a positive duration, not '{span_str}'"
                ))
            })?;
            let end = reference_date.subtract(ago_dur);
            let start = end.subtract(span_dur);
            let label = format!(
                "slice:ago={},span={} ({start}..{end})",
                ago_dur.as_compact(),
                span_dur.as_compact()
            );
            return Ok(Some(DateRange {
                from: Some(start),
                to: Some(end),
                label,
            }));
        }

        if let Some(raw_win) = self
            .window
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let Some(dur) = DurationSpec::parse(raw_win)? else {
                return Ok(None);
            };
            let start = reference_date.subtract(dur);
            let label = format!("window:{} ({start}..{reference_date})", dur.as_compact());
            return Ok(Some(DateRange {
                from: Some(start),
                to: Some(reference_date),
                label,
            }));
        }

        Ok(None)
    }
}

/// Returns `true` strictly when `published_at` parses as a structured ISO date
/// (`YYYY-MM-DD`, optionally followed by a time suffix) strictly earlier than
/// `target_date` (`published_at < target_date`).
///
/// Missing (`None`) or malformed values return `false`. Never scans Markdown or
/// free text with regular expressions.
#[must_use]
pub fn is_strictly_before_iso_date(published_at: Option<&str>, target_date: CivilDate) -> bool {
    let Some(raw) = published_at else {
        return false;
    };
    let Some(date) = CivilDate::parse_ymd(raw) else {
        return false;
    };
    date < target_date
}

/// Retains only documents whose structured `published_date` is strictly earlier
/// than `target_date` (`published_date < target_date`).
#[must_use]
pub fn filter_strictly_before_date(
    docs: Vec<ResearchDocument>,
    target_date: CivilDate,
) -> Vec<ResearchDocument> {
    docs.into_iter()
        .filter(|doc| is_strictly_before_iso_date(doc.published_date.as_deref(), target_date))
        .collect()
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn days_in_month(year: i32, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

fn subtract_months(date: CivilDate, months: u32) -> CivilDate {
    let total_months = i64::from(date.year) * 12 + i64::from(date.month - 1);
    let target = total_months.saturating_sub(i64::from(months));
    let new_year = target.div_euclid(12) as i32;
    let new_month = (target.rem_euclid(12) + 1) as u8;
    let new_day = date.day.min(days_in_month(new_year, new_month));
    CivilDate {
        year: new_year,
        month: new_month,
        day: new_day,
    }
}

// Howard Hinnant's proleptic Gregorian calendar conversion algorithms (public domain).
fn days_from_civil(year: i32, month: u8, day: u8) -> i64 {
    let y = i64::from(year) - i64::from(month <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400; // [0, 399]
    let m = i64::from(month);
    let d = i64::from(day);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> CivilDate {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = mp + if mp < 10 { 3 } else { -9 }; // [1, 12]
    let year = (y + i64::from(m <= 2)) as i32;
    CivilDate {
        year,
        month: m as u8,
        day: d as u8,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_presets_and_flexible_durations() {
        let ref_date = CivilDate::new(2026, 6, 15).expect("valid date");

        for preset in ["24h", "1d", "7d", "30d", "3m", "6m", "1y", "5y"] {
            let range = TimeFilter::window(preset)
                .resolve(ref_date)
                .expect("valid")
                .expect("active");
            assert!(range.from.is_some());
            assert_eq!(range.to, Some(ref_date));
        }

        assert!(
            TimeFilter::window("all")
                .resolve(ref_date)
                .expect("valid")
                .is_none()
        );

        let two_weeks = TimeFilter::window("2w")
            .resolve(ref_date)
            .expect("valid")
            .expect("active");
        assert_eq!(two_weeks.from, CivilDate::new(2026, 6, 1));

        let eighteen_months = TimeFilter::window("18m")
            .resolve(ref_date)
            .expect("valid")
            .expect("active");
        assert_eq!(eighteen_months.from, CivilDate::new(2024, 12, 15));

        let four_years = TimeFilter::window("4y")
            .resolve(ref_date)
            .expect("valid")
            .expect("active");
        assert_eq!(four_years.from, CivilDate::new(2022, 6, 15));
    }

    #[test]
    fn parses_explicit_range_and_rejects_inverted() {
        let ref_date = CivilDate::new(2026, 6, 15).expect("valid date");
        let range = TimeFilter::range(Some("2024-01-10"), Some("2025-03-20"))
            .resolve(ref_date)
            .expect("valid")
            .expect("active");
        assert_eq!(range.from, CivilDate::new(2024, 1, 10));
        assert_eq!(range.to, CivilDate::new(2025, 3, 20));
        assert_eq!(
            range.matches_doc(Some("2024-06-01"), Some(2024)),
            DateMatch::InRange
        );
        assert_eq!(
            range.matches_doc(Some("2023-12-31"), Some(2023)),
            DateMatch::OutOfRange
        );
        assert_eq!(range.matches_doc(None, None), DateMatch::Undated);

        assert!(
            TimeFilter::range(Some("2026-05-01"), Some("2025-01-01"))
                .resolve(ref_date)
                .is_err()
        );
    }

    #[test]
    fn parses_historical_ago_plus_span_slice() {
        let ref_date = CivilDate::new(2026, 6, 15).expect("valid date");
        let slice = TimeFilter::historical_slice("2y", "3m")
            .resolve(ref_date)
            .expect("valid")
            .expect("active");
        assert_eq!(slice.to, CivilDate::new(2024, 6, 15));
        assert_eq!(slice.from, CivilDate::new(2024, 3, 15));
        assert!(slice.label.contains("ago=2y,span=3m"));

        assert!(
            TimeFilter {
                ago: Some("2y".to_string()),
                span: None,
                ..Default::default()
            }
            .resolve(ref_date)
            .is_err()
        );
    }

    #[test]
    fn parses_source_csv_filter() {
        let sources =
            ResearchSource::parse_csv("web,hn,reddit,arxiv,news,polymarket,hn").expect("valid");
        assert_eq!(
            sources,
            vec![
                ResearchSource::Web,
                ResearchSource::Hn,
                ResearchSource::Reddit,
                ResearchSource::Arxiv,
                ResearchSource::News,
                ResearchSource::Polymarket,
            ]
        );
        assert!(ResearchSource::parse_csv("web,invalid_src").is_err());
    }

    #[test]
    fn handles_month_clamping_and_roundtrip_days() {
        let leap = CivilDate::new(2024, 2, 29).expect("valid");
        let minus_year = leap.subtract(DurationSpec::parse("1y").unwrap().unwrap());
        assert_eq!(minus_year, CivilDate::new(2023, 2, 28).unwrap());
        assert_eq!(civil_from_days(leap.to_days()), leap);
    }

    #[test]
    fn strict_temporal_cutoff_uses_structured_iso_dates_only() {
        let cutoff = CivilDate::new(2026, 6, 15).expect("valid");
        assert!(is_strictly_before_iso_date(Some("2026-06-14"), cutoff));
        assert!(is_strictly_before_iso_date(
            Some("2025-12-31T23:59:59Z"),
            cutoff
        ));
        assert!(!is_strictly_before_iso_date(Some("2026-06-15"), cutoff));
        assert!(!is_strictly_before_iso_date(Some("2026-06-16"), cutoff));
        assert!(!is_strictly_before_iso_date(None, cutoff));
        assert!(!is_strictly_before_iso_date(
            Some("Published on 2020-01-01 in markdown"),
            cutoff
        ));

        let mk = |url: &str, date: Option<&str>| ResearchDocument {
            url: url.to_string(),
            domain: "example.org".to_string(),
            title: "T".to_string(),
            snippet: String::new(),
            body: "2020-01-01 inside body must be ignored".to_string(),
            source_kind: crate::types::SourceKind::Web,
            engine: "test".to_string(),
            published_year: None,
            published_date: date.map(str::to_string),
            rrf_score: 0.1,
            depth: 1,
            origin_angle: crate::types::ResearchAngle::Overview,
            outbound_links: Vec::new(),
        };
        let filtered = filter_strictly_before_date(
            vec![
                mk("https://a.example/before", Some("2026-06-14")),
                mk("https://a.example/equal", Some("2026-06-15")),
                mk("https://a.example/after", Some("2026-07-01")),
                mk("https://a.example/missing", None),
            ],
            cutoff,
        );
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].url, "https://a.example/before");
    }
}
