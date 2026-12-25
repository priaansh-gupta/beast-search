#![forbid(unsafe_code)]
//! Zero-LLM deterministic facet classification and analytics for `bs-jobs`.
//!
//! Classifies `work_mode`, `seniority`, `category`, `skills`, and `employment_type`
//! using curated dictionaries and word-boundary matching, plus [`analyze_jobs`] for
//! aggregating top skills, seniority counts, and salary statistics.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::types::JobRecord;

/// Extracted deterministic facets for a single job posting.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FacetClassification {
    /// Work arrangement: `"remote"`, `"hybrid"`, or `"onsite"`.
    pub work_mode: Option<String>,
    /// Seniority level: `"intern"`, `"junior"`, `"mid"`, `"senior"`, `"staff"`, `"lead"`, `"principal"`, or `"director"`.
    pub seniority: Option<String>,
    /// Role category: `"backend"`, `"frontend"`, `"fullstack"`, `"ml"`, `"devops"`, `"mobile"`, `"security"`, `"data"`, `"design"`, or `"product"`.
    pub category: Option<String>,
    /// Curated normalized skill tags found in title/snippet.
    pub skills: Vec<String>,
    /// Employment type: `"full_time"`, `"part_time"`, `"contract"`, or `"internship"`.
    pub employment_type: Option<String>,
}

/// Summary statistics for annual-equivalent salaries across a set of jobs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SalaryStats {
    /// Number of job records with at least one salary bound.
    pub count: usize,
    /// Lowest observed annual salary.
    pub min: u64,
    /// Highest observed annual salary.
    pub max: u64,
    /// Median annual salary (midpoint of each job's range when both bounds exist).
    pub median: u64,
    /// Arithmetic mean of each job's salary midpoint.
    pub mean: u64,
}

/// Aggregated analytics across a slice of [`JobRecord`] items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobAnalytics {
    /// Total number of jobs analyzed.
    pub total_jobs: usize,
    /// Most frequent skills sorted by count descending, then name ascending.
    pub top_skills: Vec<(String, usize)>,
    /// Count of jobs per seniority level.
    pub seniority_counts: BTreeMap<String, usize>,
    /// Count of jobs per work mode.
    pub work_mode_counts: BTreeMap<String, usize>,
    /// Count of jobs per role category.
    pub category_counts: BTreeMap<String, usize>,
    /// Count of jobs per employment type.
    pub employment_type_counts: BTreeMap<String, usize>,
    /// Salary statistics when at least one job has salary data.
    pub salary_stats: Option<SalaryStats>,
}

/// Curated skill dictionary mapping canonical tag -> lowercase aliases.
const SKILL_DICTIONARY: &[(&str, &[&str])] = &[
    ("rust", &["rust", "rustlang"]),
    ("python", &["python"]),
    ("typescript", &["typescript"]),
    ("javascript", &["javascript", "ecmascript"]),
    ("go", &["golang"]),
    ("java", &["java"]),
    ("kotlin", &["kotlin"]),
    ("swift", &["swift"]),
    ("csharp", &["c#", "csharp", ".net", "dotnet"]),
    ("cpp", &["c++", "cpp"]),
    ("ruby", &["ruby", "rails", "ruby on rails"]),
    ("php", &["php", "laravel"]),
    ("scala", &["scala"]),
    ("sql", &["sql"]),
    ("postgres", &["postgres", "postgresql"]),
    ("mysql", &["mysql"]),
    ("mongodb", &["mongodb", "mongo"]),
    ("redis", &["redis"]),
    ("kafka", &["kafka"]),
    ("react", &["react", "reactjs", "react.js"]),
    ("nextjs", &["next.js", "nextjs"]),
    ("vue", &["vue", "vuejs", "vue.js"]),
    ("angular", &["angular"]),
    ("nodejs", &["node.js", "nodejs"]),
    ("graphql", &["graphql"]),
    ("grpc", &["grpc"]),
    ("docker", &["docker"]),
    ("kubernetes", &["kubernetes", "k8s"]),
    ("terraform", &["terraform"]),
    ("aws", &["aws", "amazon web services"]),
    ("gcp", &["gcp", "google cloud"]),
    ("azure", &["azure"]),
    ("linux", &["linux"]),
    (
        "ci/cd",
        &["ci/cd", "github actions", "gitlab ci", "jenkins"],
    ),
    ("pytorch", &["pytorch"]),
    ("tensorflow", &["tensorflow"]),
    ("llm", &["llm", "llms", "large language model"]),
    ("spark", &["spark", "pyspark"]),
    ("airflow", &["airflow"]),
    ("dbt", &["dbt"]),
    ("snowflake", &["snowflake"]),
    ("figma", &["figma"]),
];

/// Returns `true` if `needle` appears as a whole word/token inside lowercase `haystack`.
fn contains_token(haystack: &str, needle: &str) -> bool {
    let nlen = needle.len();
    if nlen == 0 {
        return false;
    }
    let bytes = haystack.as_bytes();
    let mut start = 0;
    while let Some(pos) = haystack[start..].find(needle) {
        let abs = start + pos;
        let end = abs + nlen;
        let left_ok = abs == 0 || !is_word_byte(bytes[abs - 1]);
        let right_ok = end == bytes.len() || !is_word_byte(bytes[end]);
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
    }
    false
}

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Classifies work arrangement (`"remote"`, `"hybrid"`, `"onsite"`).
#[must_use]
pub fn classify_work_mode(
    title: &str,
    location: &str,
    text: &str,
    remote_flag: bool,
) -> Option<String> {
    let combined = format!("{title} {location} {text}").to_ascii_lowercase();
    if contains_token(&combined, "hybrid") {
        return Some("hybrid".to_string());
    }
    if remote_flag
        || contains_token(&combined, "remote")
        || contains_token(&combined, "work from home")
        || contains_token(&combined, "wfh")
        || contains_token(&combined, "distributed")
    {
        return Some("remote".to_string());
    }
    if contains_token(&combined, "onsite")
        || contains_token(&combined, "on-site")
        || contains_token(&combined, "in-office")
        || contains_token(&combined, "in office")
    {
        return Some("onsite".to_string());
    }
    None
}

/// Classifies seniority level from title (and falls back to text when unambiguous).
#[must_use]
pub fn classify_seniority(title: &str, _text: &str) -> Option<String> {
    let t = title.to_ascii_lowercase();
    if contains_token(&t, "intern") || contains_token(&t, "internship") {
        Some("intern".to_string())
    } else if contains_token(&t, "director")
        || contains_token(&t, "vp")
        || contains_token(&t, "vice president")
        || contains_token(&t, "head of")
    {
        Some("director".to_string())
    } else if contains_token(&t, "principal") || contains_token(&t, "distinguished") {
        Some("principal".to_string())
    } else if contains_token(&t, "staff") {
        Some("staff".to_string())
    } else if contains_token(&t, "lead") || contains_token(&t, "tech lead") {
        Some("lead".to_string())
    } else if contains_token(&t, "senior") || contains_token(&t, "sr") || contains_token(&t, "sr.")
    {
        Some("senior".to_string())
    } else if contains_token(&t, "junior")
        || contains_token(&t, "jr")
        || contains_token(&t, "jr.")
        || contains_token(&t, "entry level")
        || contains_token(&t, "entry-level")
        || contains_token(&t, "associate")
    {
        Some("junior".to_string())
    } else if contains_token(&t, "mid")
        || contains_token(&t, "mid-level")
        || contains_token(&t, "mid level")
        || contains_token(&t, "software engineer ii")
        || contains_token(&t, "engineer ii")
    {
        Some("mid".to_string())
    } else {
        None
    }
}

/// Classifies primary role category from title and snippet.
#[must_use]
pub fn classify_category(title: &str, text: &str) -> Option<String> {
    let t = title.to_ascii_lowercase();
    let combined = format!("{t} {}", text.to_ascii_lowercase());

    if contains_token(&t, "security")
        || contains_token(&t, "appsec")
        || contains_token(&t, "infosec")
        || contains_token(&t, "cybersecurity")
        || contains_token(&t, "pentest")
    {
        Some("security".to_string())
    } else if contains_token(&t, "machine learning")
        || contains_token(&t, "ml")
        || contains_token(&t, "ai engineer")
        || contains_token(&t, "deep learning")
        || contains_token(&t, "llm")
    {
        Some("ml".to_string())
    } else if contains_token(&t, "data engineer")
        || contains_token(&t, "data scientist")
        || contains_token(&t, "analytics engineer")
        || contains_token(&t, "bi engineer")
    {
        Some("data".to_string())
    } else if contains_token(&t, "devops")
        || contains_token(&t, "sre")
        || contains_token(&t, "site reliability")
        || contains_token(&t, "platform engineer")
        || contains_token(&t, "infrastructure")
        || contains_token(&t, "cloud engineer")
    {
        Some("devops".to_string())
    } else if contains_token(&t, "mobile")
        || contains_token(&t, "ios")
        || contains_token(&t, "android")
        || contains_token(&t, "react native")
        || contains_token(&t, "flutter")
    {
        Some("mobile".to_string())
    } else if contains_token(&t, "fullstack")
        || contains_token(&t, "full-stack")
        || contains_token(&t, "full stack")
    {
        Some("fullstack".to_string())
    } else if contains_token(&t, "frontend")
        || contains_token(&t, "front-end")
        || contains_token(&t, "front end")
        || contains_token(&t, "ui engineer")
    {
        Some("frontend".to_string())
    } else if contains_token(&t, "backend")
        || contains_token(&t, "back-end")
        || contains_token(&t, "back end")
        || contains_token(&t, "systems engineer")
        || contains_token(&t, "api engineer")
    {
        Some("backend".to_string())
    } else if contains_token(&t, "designer")
        || contains_token(&t, "ux")
        || contains_token(&t, "product design")
    {
        Some("design".to_string())
    } else if contains_token(&t, "product manager") || contains_token(&t, "product management") {
        Some("product".to_string())
    } else if contains_token(&combined, "backend") {
        Some("backend".to_string())
    } else if contains_token(&combined, "frontend") {
        Some("frontend".to_string())
    } else {
        None
    }
}

/// Classifies employment type (`"full_time"`, `"part_time"`, `"contract"`, `"internship"`).
#[must_use]
pub fn classify_employment_type(title: &str, text: &str) -> Option<String> {
    let combined = format!(
        "{} {}",
        title.to_ascii_lowercase(),
        text.to_ascii_lowercase()
    );
    if contains_token(&combined, "internship") || contains_token(&combined, "intern") {
        Some("internship".to_string())
    } else if contains_token(&combined, "part-time")
        || contains_token(&combined, "part time")
        || contains_token(&combined, "part_time")
    {
        Some("part_time".to_string())
    } else if contains_token(&combined, "contract")
        || contains_token(&combined, "contractor")
        || contains_token(&combined, "freelance")
    {
        Some("contract".to_string())
    } else if contains_token(&combined, "full-time")
        || contains_token(&combined, "full time")
        || contains_token(&combined, "full_time")
        || contains_token(&combined, "permanent")
    {
        Some("full_time".to_string())
    } else {
        None
    }
}

/// Extracts canonical skill tags from job title and description text.
#[must_use]
pub fn extract_skills(title: &str, text: &str) -> Vec<String> {
    let combined = format!(
        "{} {}",
        title.to_ascii_lowercase(),
        text.to_ascii_lowercase()
    );
    let mut skills = Vec::new();
    for (canonical, aliases) in SKILL_DICTIONARY {
        if aliases.iter().any(|alias| contains_token(&combined, alias)) {
            skills.push((*canonical).to_string());
        }
    }
    skills
}

/// Runs all deterministic facet classifiers on a job's fields.
#[must_use]
pub fn classify_facets(
    title: &str,
    location: &str,
    text: &str,
    remote_flag: bool,
) -> FacetClassification {
    FacetClassification {
        work_mode: classify_work_mode(title, location, text, remote_flag),
        seniority: classify_seniority(title, text),
        category: classify_category(title, text),
        skills: extract_skills(title, text),
        employment_type: classify_employment_type(title, text),
    }
}

/// Populates missing facet fields on a [`JobRecord`] in place.
pub fn enrich_job_facets(job: &mut JobRecord) {
    let text = job.snippet.as_deref().unwrap_or("");
    let facets = classify_facets(&job.title, &job.location, text, job.remote);
    if job.work_mode.is_none() {
        job.work_mode = facets.work_mode;
    }
    if job.seniority.is_none() {
        job.seniority = facets.seniority;
    }
    if job.category.is_none() {
        job.category = facets.category;
    }
    if job.employment_type.is_none() {
        job.employment_type = facets.employment_type;
    }
    if job.skills.is_empty() {
        job.skills = facets.skills;
    }
}

/// Aggregates top skills, seniority/work-mode/category/employment counts, and salary stats.
#[must_use]
pub fn analyze_jobs(jobs: &[JobRecord]) -> JobAnalytics {
    let mut skill_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut seniority_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut work_mode_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut category_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut employment_type_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut midpoints: Vec<u64> = Vec::new();
    let mut salary_min_overall: Option<u64> = None;
    let mut salary_max_overall: Option<u64> = None;

    for job in jobs {
        let text = job.snippet.as_deref().unwrap_or("");
        let derived = classify_facets(&job.title, &job.location, text, job.remote);

        let skills = if job.skills.is_empty() {
            &derived.skills
        } else {
            &job.skills
        };
        for s in skills {
            *skill_counts.entry(s.clone()).or_insert(0) += 1;
        }

        if let Some(v) = job.seniority.as_ref().or(derived.seniority.as_ref()) {
            *seniority_counts.entry(v.clone()).or_insert(0) += 1;
        }
        if let Some(v) = job.work_mode.as_ref().or(derived.work_mode.as_ref()) {
            *work_mode_counts.entry(v.clone()).or_insert(0) += 1;
        }
        if let Some(v) = job.category.as_ref().or(derived.category.as_ref()) {
            *category_counts.entry(v.clone()).or_insert(0) += 1;
        }
        if let Some(v) = job
            .employment_type
            .as_ref()
            .or(derived.employment_type.as_ref())
        {
            *employment_type_counts.entry(v.clone()).or_insert(0) += 1;
        }

        match (job.salary_min, job.salary_max) {
            (Some(lo), Some(hi)) => {
                let (lo, hi) = if lo <= hi { (lo, hi) } else { (hi, lo) };
                salary_min_overall = Some(salary_min_overall.map_or(lo, |m| m.min(lo)));
                salary_max_overall = Some(salary_max_overall.map_or(hi, |m| m.max(hi)));
                midpoints.push(lo + (hi - lo) / 2);
            }
            (Some(v), None) | (None, Some(v)) => {
                salary_min_overall = Some(salary_min_overall.map_or(v, |m| m.min(v)));
                salary_max_overall = Some(salary_max_overall.map_or(v, |m| m.max(v)));
                midpoints.push(v);
            }
            (None, None) => {}
        }
    }

    let mut top_skills: Vec<(String, usize)> = skill_counts.into_iter().collect();
    top_skills.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

    let salary_stats = if midpoints.is_empty() {
        None
    } else {
        midpoints.sort_unstable();
        let len = midpoints.len();
        let median = if len % 2 == 1 {
            midpoints[len / 2]
        } else {
            midpoints[len / 2 - 1] + (midpoints[len / 2] - midpoints[len / 2 - 1]) / 2
        };
        let sum: u128 = midpoints.iter().map(|&v| u128::from(v)).sum();
        let mean = (sum / len as u128) as u64;
        Some(SalaryStats {
            count: len,
            min: salary_min_overall.unwrap_or(0),
            max: salary_max_overall.unwrap_or(0),
            median,
            mean,
        })
    };

    JobAnalytics {
        total_jobs: jobs.len(),
        top_skills,
        seniority_counts,
        work_mode_counts,
        category_counts,
        employment_type_counts,
        salary_stats,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::JobTier;

    fn make_job(
        title: &str,
        location: &str,
        snippet: &str,
        salary: Option<(u64, u64)>,
    ) -> JobRecord {
        JobRecord {
            title: title.to_string(),
            company: "Acme".to_string(),
            location: location.to_string(),
            salary_min: salary.map(|s| s.0),
            salary_max: salary.map(|s| s.1),
            currency: salary.map(|_| "USD".to_string()),
            remote: false,
            posted: None,
            apply_url: "https://example.com/job/1".to_string(),
            source: "test".to_string(),
            country: "US".to_string(),
            snippet: Some(snippet.to_string()),
            tier: JobTier::Ats,
            score: 0.0,
            work_mode: None,
            seniority: None,
            category: None,
            skills: Vec::new(),
            employment_type: None,
        }
    }

    #[test]
    fn classifies_facets_deterministically() {
        let f = classify_facets(
            "Senior Rust Backend Engineer",
            "Remote - US",
            "Full-time role building distributed APIs with Rust, Postgres, Kafka, and Kubernetes.",
            true,
        );
        assert_eq!(f.work_mode.as_deref(), Some("remote"));
        assert_eq!(f.seniority.as_deref(), Some("senior"));
        assert_eq!(f.category.as_deref(), Some("backend"));
        assert_eq!(f.employment_type.as_deref(), Some("full_time"));
        assert!(f.skills.contains(&"rust".to_string()));
        assert!(f.skills.contains(&"postgres".to_string()));
        assert!(f.skills.contains(&"kafka".to_string()));
        assert!(f.skills.contains(&"kubernetes".to_string()));
    }

    #[test]
    fn hybrid_takes_precedence_over_remote_flag() {
        assert_eq!(
            classify_work_mode("Staff Engineer", "Hybrid (NYC)", "", true).as_deref(),
            Some("hybrid")
        );
    }

    #[test]
    fn analyzes_jobs_and_computes_salary_stats() {
        let jobs = vec![
            make_job(
                "Senior Backend Engineer",
                "Remote",
                "Rust and Postgres full-time",
                Some((140_000, 180_000)),
            ),
            make_job(
                "Junior Frontend Engineer",
                "Onsite",
                "React and TypeScript with Postgres",
                Some((80_000, 100_000)),
            ),
        ];
        let stats = analyze_jobs(&jobs);
        assert_eq!(stats.total_jobs, 2);
        assert_eq!(stats.top_skills[0], ("postgres".to_string(), 2));
        assert_eq!(stats.seniority_counts.get("senior"), Some(&1));
        assert_eq!(stats.seniority_counts.get("junior"), Some(&1));
        let sal = stats.salary_stats.expect("salary stats");
        assert_eq!(sal.count, 2);
        assert_eq!(sal.min, 80_000);
        assert_eq!(sal.max, 180_000);
        assert_eq!(sal.median, 125_000);
        assert_eq!(sal.mean, 125_000);
    }
}
