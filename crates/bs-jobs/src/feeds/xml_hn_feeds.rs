#![forbid(unsafe_code)]
//! Tier 2 XML/Algolia feed parsers: WeWorkRemotely RSS and HN "Who's Hiring".

use serde_json::Value;

use crate::normalize::{
    decode_html_entities_fixed_point, detect_remote, infer_country, parse_salary,
    strip_html_snippet,
};
use crate::types::{JobError, JobRecord, JobResult, JobTier};
use crate::xml_safe::{MAX_XML_BYTES, MAX_XML_ITEMS, parse_xml_items};

const MAX_HN_COMPANY_CHARS: usize = 80;

/// Parses WeWorkRemotely RSS XML (`https://weworkremotely.com/remote-jobs.rss`) via `quick-xml 0.42`.
pub fn parse_weworkremotely_rss(xml: &str) -> JobResult<Vec<JobRecord>> {
    let items = parse_xml_items(xml, "item", MAX_XML_BYTES, MAX_XML_ITEMS, "weworkremotely")?;
    let mut out = Vec::with_capacity(items.len());
    for fields in items {
        let Some(raw_title) = fields
            .get("title")
            .map(|t| decode_html_entities_fixed_point(t))
        else {
            continue;
        };
        let Some(apply_url) = fields.get("link").cloned() else {
            continue;
        };
        // WWR titles follow `"Company: Role Title"`.
        let (company, title) = match raw_title.split_once(':') {
            Some((c, t)) => (c.trim().to_string(), t.trim().to_string()),
            None => ("Unknown".to_string(), raw_title),
        };
        let location = fields
            .get("region")
            .map(|r| decode_html_entities_fixed_point(r))
            .unwrap_or_else(|| "Remote".to_string());
        let posted = fields.get("pubDate").cloned();
        let desc = fields.get("description").cloned().unwrap_or_default();
        let snippet = strip_html_snippet(&desc, 240);
        let salary = parse_salary(&desc).or_else(|| parse_salary(&title));
        let country = infer_country(&location, "GLOBAL");
        out.push(JobRecord {
            title,
            company,
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote: true,
            posted,
            apply_url,
            source: "weworkremotely".to_string(),
            country,
            snippet,
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        });
    }
    Ok(out)
}

/// Parses Hacker News Algolia "Who's Hiring" comment search results.
pub fn parse_hn_whos_hiring(body: &str) -> JobResult<Vec<JobRecord>> {
    let val: Value = serde_json::from_str(body).map_err(|e| JobError::Parse {
        source_name: "hn_hiring".to_string(),
        message: e.to_string(),
    })?;
    let Some(hits) = val.get("hits").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::with_capacity(hits.len());
    for hit in hits {
        let Some(raw_text) = hit.get("comment_text").and_then(Value::as_str) else {
            continue;
        };
        let Some(clean) = strip_html_snippet(raw_text, 600) else {
            continue;
        };
        let object_id = hit.get("objectID").and_then(Value::as_str).unwrap_or("");
        if object_id.is_empty() {
            continue;
        }
        let apply_url = format!("https://news.ycombinator.com/item?id={object_id}");
        let posted = hit
            .get("created_at")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);

        // HN "Who's Hiring" first line usually uses pipe-separated fields:
        // "Company | Role | Location | Remote | Salary".
        let first_line = raw_text.split("<p>").next().unwrap_or(raw_text);
        let first_clean = strip_html_snippet(first_line, 240).unwrap_or_default();
        let parts: Vec<&str> = first_clean.split('|').map(str::trim).collect();
        if parts.len() < 2 {
            continue;
        }
        let company = parts[0];
        let title = parts[1];
        if company.is_empty() || title.is_empty() || company.chars().count() > MAX_HN_COMPANY_CHARS
        {
            continue;
        }
        let company = company.to_string();
        let title = title.to_string();
        let location = parts
            .get(2)
            .filter(|s| !s.is_empty())
            .copied()
            .unwrap_or("See post")
            .to_string();

        let salary = parse_salary(&clean);
        let remote = detect_remote(&location, &title, Some(&clean));
        let country = infer_country(&location, "GLOBAL");
        out.push(JobRecord {
            title,
            company,
            location,
            salary_min: salary.as_ref().and_then(|s| s.min),
            salary_max: salary.as_ref().and_then(|s| s.max),
            currency: salary.map(|s| s.currency),
            remote,
            posted,
            apply_url,
            source: "hn_hiring".to_string(),
            country,
            snippet: Some(clean.chars().take(240).collect()),
            tier: JobTier::Feed,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{parse_hn_whos_hiring, parse_weworkremotely_rss};

    #[test]
    fn parse_hn_whos_hiring_rejects_prose_and_oversized_company() {
        let body = r#"{"hits":[
            {"objectID":"1","created_at":"2026-01-01T00:00:00Z","comment_text":"I think hiring is hard right now in this market and everyone should know."},
            {"objectID":"2","created_at":"2026-01-01T00:00:00Z","comment_text":"This is a very long prose sentence pretending to be a company name that definitely exceeds eighty characters in length | Engineer | Remote"},
            {"objectID":"3","created_at":"2026-01-01T00:00:00Z","comment_text":"Acme Labs | Senior Rust Engineer | Remote (US) | $180k<p>Building fast search."}
        ]}"#;
        let jobs = parse_hn_whos_hiring(body).expect("parse hn");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "Acme Labs");
        assert_eq!(jobs[0].title, "Senior Rust Engineer");
        assert_eq!(jobs[0].location, "Remote (US)");
    }

    #[test]
    fn parse_weworkremotely_rss_decodes_double_encoded_entities() {
        let xml = r#"<rss><channel><item>
            <title>Acme &amp;amp; Co: Backend&amp;nbsp;Engineer</title>
            <link>https://weworkremotely.com/jobs/1</link>
            <region>USA&amp;nbsp;Only</region>
            <description><![CDATA[&amp;lt;p&amp;gt;Great&amp;nbsp;role&amp;amp;team&amp;lt;/p&amp;gt;]]></description>
        </item></channel></rss>"#;
        let jobs = parse_weworkremotely_rss(xml).expect("parse wwr");
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "Acme & Co");
        assert_eq!(jobs[0].title, "Backend Engineer");
        assert_eq!(jobs[0].location, "USA Only");
        let snip = jobs[0].snippet.as_deref().unwrap_or("");
        assert!(!snip.contains("&amp;"), "leaked &amp;: {snip}");
        assert!(!snip.contains("&nbsp;"), "leaked &nbsp;: {snip}");
    }
}
