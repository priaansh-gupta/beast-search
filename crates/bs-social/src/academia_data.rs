#![forbid(unsafe_code)]
//! Verified, timeless reference datasets for `bs-social::academia`.
//!
//! Contains:
//! - Exactly 22 stable international and national entrance test specifications
//!   with timeless structural metadata only (zero hardcoded stale dates or fees).
//! - Exactly 12 official government and flagship international scholarship portals.
//!
//! Zero QS/THE scraping. Zero mandatory API keys.

use serde::{Deserialize, Serialize};

/// Raw GitHub JSON mirror for the Hipolabs university domains dataset.
///
/// Replaces the defunct `universities.hipolabs.com` endpoint.
pub const HIPOLABS_RAW_GITHUB_URL: &str = "https://raw.githubusercontent.com/Hipo/university-domains-list/master/world_universities_and_domains.json";

/// OpenAlex institutions endpoint (keyless daily pool; optional `OPENALEX_API_KEY`).
pub const OPENALEX_INSTITUTIONS_URL: &str = "https://api.openalex.org/institutions";

/// Research Organization Registry (ROR) API v2 organizations endpoint.
pub const ROR_ORGANIZATIONS_URL: &str = "https://api.ror.org/v2/organizations";

/// Urban Institute Education Data Portal base URL (IPEDS / College Scorecard).
pub const URBAN_EDUCATION_API_BASE: &str = "https://educationdata.urban.org/api/v1";

/// Timeless static specification for a standardized entrance examination.
#[derive(Debug, Clone, Copy)]
pub struct EntranceTestSpec {
    /// Canonical lowercase slug identifier.
    pub id: &'static str,
    /// Official exam name.
    pub name: &'static str,
    /// Common search aliases or abbreviations.
    pub aliases: &'static [&'static str],
    /// Conducting or administering examination body.
    pub exam_body: &'static str,
    /// Primary ISO country codes or region labels where the test is used/accepted.
    pub countries: &'static [&'static str],
    /// Target academic/career level (`ug`, `masters`, `phd`, `professional`, `civil_service`, `language`).
    pub target_level: &'static [&'static str],
    /// Core exam sections.
    pub sections: &'static [&'static str],
    /// Official scoring scale description (timeless structure, no fee/date data).
    pub score_scale: &'static str,
    /// Timeless score validity policy note.
    pub validity_note: &'static str,
    /// Official exam information URL.
    pub official_url: &'static str,
    /// Official registration portal URL.
    pub registration_url: &'static str,
    /// Whether the official registration/information URL typically rotates annually.
    pub annual_url_rotates: bool,
}

/// Serializable owned representation of an [`EntranceTestSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntranceTestRecord {
    /// Canonical lowercase slug identifier.
    pub id: String,
    /// Official exam name.
    pub name: String,
    /// Common search aliases or abbreviations.
    pub aliases: Vec<String>,
    /// Conducting or administering examination body.
    pub exam_body: String,
    /// Primary ISO country codes or region labels where the test is used/accepted.
    pub countries: Vec<String>,
    /// Target academic/career level tags.
    pub target_level: Vec<String>,
    /// Core exam sections.
    pub sections: Vec<String>,
    /// Official scoring scale description.
    pub score_scale: String,
    /// Timeless score validity policy note.
    pub validity_note: String,
    /// Official exam information URL.
    pub official_url: String,
    /// Official registration portal URL.
    pub registration_url: String,
    /// Whether the official registration/information URL typically rotates annually.
    pub annual_url_rotates: bool,
}

impl From<&EntranceTestSpec> for EntranceTestRecord {
    fn from(spec: &EntranceTestSpec) -> Self {
        Self {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            aliases: spec.aliases.iter().map(|s| (*s).to_string()).collect(),
            exam_body: spec.exam_body.to_string(),
            countries: spec.countries.iter().map(|s| (*s).to_string()).collect(),
            target_level: spec.target_level.iter().map(|s| (*s).to_string()).collect(),
            sections: spec.sections.iter().map(|s| (*s).to_string()).collect(),
            score_scale: spec.score_scale.to_string(),
            validity_note: spec.validity_note.to_string(),
            official_url: spec.official_url.to_string(),
            registration_url: spec.registration_url.to_string(),
            annual_url_rotates: spec.annual_url_rotates,
        }
    }
}

/// Exactly 22 verified stable entrance examination specifications.
///
/// Deliberately excludes volatile fees and exam dates; use `--live-dates` to check
/// current official announcements.
pub const ENTRANCE_TESTS: &[EntranceTestSpec] = &[
    EntranceTestSpec {
        id: "sat",
        name: "SAT",
        aliases: &["digital sat", "college board sat"],
        exam_body: "College Board",
        countries: &["US", "CA", "GLOBAL"],
        target_level: &["ug"],
        sections: &["Reading and Writing", "Math"],
        score_scale: "400–1600 total (200–800 per section)",
        validity_note: "Scores remain reportable on College Board records; admissions offices typically expect recent results within roughly 5 years.",
        official_url: "https://satsuite.collegeboard.org/sat",
        registration_url: "https://mysat.collegeboard.org/",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "act",
        name: "ACT",
        aliases: &["american college testing"],
        exam_body: "ACT, Inc.",
        countries: &["US", "CA", "GLOBAL"],
        target_level: &["ug"],
        sections: &[
            "English",
            "Math",
            "Reading",
            "Science (optional on enhanced format)",
            "Writing (optional)",
        ],
        score_scale: "1–36 composite",
        validity_note: "Scores remain on record with ACT; institutions typically evaluate results from recent years.",
        official_url: "https://www.act.org/content/act/en/products-and-services/the-act.html",
        registration_url: "https://my.act.org/",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "gre",
        name: "GRE",
        aliases: &["gre general", "graduate record examination"],
        exam_body: "ETS (Educational Testing Service)",
        countries: &["US", "CA", "UK", "EU", "GLOBAL"],
        target_level: &["masters", "phd"],
        sections: &[
            "Verbal Reasoning",
            "Quantitative Reasoning",
            "Analytical Writing",
        ],
        score_scale: "Verbal 130–170; Quant 130–170; Analytical Writing 0–6 (0.5 increments)",
        validity_note: "Valid for 5 years after the test date.",
        official_url: "https://www.ets.org/gre.html",
        registration_url: "https://ereg.ets.org/ereg/public/jump?p=GRI",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "gmat_focus",
        name: "GMAT Focus",
        aliases: &["gmat", "gmat focus edition"],
        exam_body: "GMAC (Graduate Management Admission Council)",
        countries: &["US", "UK", "EU", "CA", "SG", "GLOBAL"],
        target_level: &["masters", "phd", "professional"],
        sections: &[
            "Quantitative Reasoning",
            "Verbal Reasoning",
            "Data Insights",
        ],
        score_scale: "205–805 total (each section 60–90)",
        validity_note: "Valid for 5 years from the exam date.",
        official_url: "https://www.mba.com/exams/gmat-exam",
        registration_url: "https://www.mba.com/exams/gmat-exam/register",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "lsat",
        name: "LSAT",
        aliases: &["law school admission test"],
        exam_body: "LSAC (Law School Admission Council)",
        countries: &["US", "CA"],
        target_level: &["professional"],
        sections: &[
            "Logical Reasoning (2 scored sections)",
            "Reading Comprehension",
            "Unscored Experimental",
            "Argumentative Writing",
        ],
        score_scale: "120–180",
        validity_note: "LSAC keeps reportable scores for 5 years.",
        official_url: "https://www.lsac.org/lsat",
        registration_url: "https://jd.lsac.org/",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "mcat",
        name: "MCAT",
        aliases: &["medical college admission test"],
        exam_body: "AAMC (Association of American Medical Colleges)",
        countries: &["US", "CA"],
        target_level: &["professional"],
        sections: &[
            "Chemical and Physical Foundations of Biological Systems",
            "Critical Analysis and Reasoning Skills",
            "Biological and Biochemical Foundations of Living Systems",
            "Psychological, Social, and Biological Foundations of Behavior",
        ],
        score_scale: "472–528 total (118–132 per section)",
        validity_note: "Most medical schools accept scores that are 2–3 years old; check individual school policies.",
        official_url: "https://students-residents.aamc.org/taking-mcat-exam/taking-mcat-exam",
        registration_url: "https://students-residents.aamc.org/register-mcat-exam/register-mcat-exam",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "toefl_ibt",
        name: "TOEFL iBT",
        aliases: &["toefl", "ets toefl"],
        exam_body: "ETS (Educational Testing Service)",
        countries: &["US", "CA", "UK", "AU", "EU", "GLOBAL"],
        target_level: &["ug", "masters", "phd", "language"],
        sections: &["Reading", "Listening", "Speaking", "Writing"],
        score_scale: "0–120 total (0–30 per section)",
        validity_note: "Valid for 2 years after the test date.",
        official_url: "https://www.ets.org/toefl/test-takers/ibt.html",
        registration_url: "https://v2.ereg.ets.org/ereg/public/jump?_p=TEL",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "ielts",
        name: "IELTS",
        aliases: &["ielts academic", "ielts general"],
        exam_body: "British Council, IDP: IELTS Australia, and Cambridge University Press & Assessment",
        countries: &["UK", "AU", "CA", "NZ", "US", "EU", "GLOBAL"],
        target_level: &["ug", "masters", "phd", "language"],
        sections: &["Listening", "Reading", "Writing", "Speaking"],
        score_scale: "0–9 band score (0.5 increments)",
        validity_note: "Recommended validity is 2 years from the test date.",
        official_url: "https://ielts.org/",
        registration_url: "https://ielts.org/take-a-test/booking-your-test",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "pte_academic",
        name: "PTE Academic",
        aliases: &["pte", "pearson test of english"],
        exam_body: "Pearson",
        countries: &["AU", "NZ", "UK", "CA", "US", "GLOBAL"],
        target_level: &["ug", "masters", "phd", "language"],
        sections: &["Speaking & Writing", "Reading", "Listening"],
        score_scale: "10–90 Global Scale of English",
        validity_note: "Scores are valid for 2 years.",
        official_url: "https://www.pearsonpte.com/pte-academic",
        registration_url: "https://www.pearsonpte.com/pte-academic/booking",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "duolingo_det",
        name: "Duolingo DET",
        aliases: &["det", "duolingo english test"],
        exam_body: "Duolingo",
        countries: &["US", "CA", "UK", "EU", "GLOBAL"],
        target_level: &["ug", "masters", "phd", "language"],
        sections: &[
            "Adaptive Reading, Writing, Listening, Speaking",
            "Writing & Speaking Sample",
        ],
        score_scale: "10–160 overall with subscores",
        validity_note: "Certified results are valid for 2 years.",
        official_url: "https://englishtest.duolingo.com/",
        registration_url: "https://englishtest.duolingo.com/register",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "jee_main",
        name: "JEE Main",
        aliases: &["joint entrance examination main", "nta jee"],
        exam_body: "National Testing Agency (NTA), India",
        countries: &["IN"],
        target_level: &["ug"],
        sections: &["Mathematics", "Physics", "Chemistry"],
        score_scale: "NTA percentile score (0–100) and raw marks",
        validity_note: "Valid for admission in the corresponding academic cycle only.",
        official_url: "https://jeemain.nta.nic.in/",
        registration_url: "https://jeemain.nta.nic.in/",
        annual_url_rotates: true,
    },
    EntranceTestSpec {
        id: "jee_advanced",
        name: "JEE Advanced",
        aliases: &["iit jee", "joint entrance examination advanced"],
        exam_body: "Organizing IIT (rotated annually) under JAB",
        countries: &["IN"],
        target_level: &["ug"],
        sections: &[
            "Paper 1 (Physics, Chemistry, Mathematics)",
            "Paper 2 (Physics, Chemistry, Mathematics)",
        ],
        score_scale: "Aggregate marks and All India Rank (AIR)",
        validity_note: "Valid for IIT admissions in the corresponding academic cycle only.",
        official_url: "https://jeeadv.ac.in/",
        registration_url: "https://jeeadv.ac.in/",
        annual_url_rotates: true,
    },
    EntranceTestSpec {
        id: "neet_ug",
        name: "NEET UG",
        aliases: &["neet", "national eligibility cum entrance test"],
        exam_body: "National Testing Agency (NTA), India",
        countries: &["IN"],
        target_level: &["ug", "professional"],
        sections: &["Physics", "Chemistry", "Biology (Botany & Zoology)"],
        score_scale: "Raw marks out of 720 and percentile rank",
        validity_note: "Valid for the current academic year; consult NMC guidelines for foreign medical study eligibility.",
        official_url: "https://neet.nta.nic.in/",
        registration_url: "https://neet.nta.nic.in/",
        annual_url_rotates: true,
    },
    EntranceTestSpec {
        id: "gate",
        name: "GATE",
        aliases: &["graduate aptitude test in engineering"],
        exam_body: "IISc Bengaluru and the seven IITs (rotated annually)",
        countries: &["IN"],
        target_level: &["masters", "phd"],
        sections: &[
            "General Aptitude",
            "Engineering Mathematics / Subject Paper",
        ],
        score_scale: "GATE Score 0–1000 and marks out of 100",
        validity_note: "GATE score is valid for 3 years from the announcement of results.",
        official_url: "https://gate2026.iitg.ac.in/",
        registration_url: "https://gate2026.iitg.ac.in/",
        annual_url_rotates: true,
    },
    EntranceTestSpec {
        id: "cat",
        name: "CAT",
        aliases: &["common admission test", "iim cat"],
        exam_body: "Indian Institutes of Management (IIMs, rotated annually)",
        countries: &["IN"],
        target_level: &["masters", "professional"],
        sections: &[
            "Verbal Ability & Reading Comprehension (VARC)",
            "Data Interpretation & Logical Reasoning (DILR)",
            "Quantitative Ability (QA)",
        ],
        score_scale: "Normalized scaled score and percentile rank",
        validity_note: "Valid for the immediately following admission cycle only.",
        official_url: "https://iimcat.ac.in/",
        registration_url: "https://iimcat.ac.in/",
        annual_url_rotates: true,
    },
    EntranceTestSpec {
        id: "upsc_cse_csat",
        name: "UPSC CSE & CSAT",
        aliases: &[
            "upsc",
            "upsc cse",
            "csat",
            "civil services examination",
            "ias exam",
        ],
        exam_body: "Union Public Service Commission (UPSC), India",
        countries: &["IN"],
        target_level: &["civil_service"],
        sections: &[
            "Prelims Paper I (General Studies)",
            "Prelims Paper II (CSAT Aptitude)",
            "Mains Written Papers",
            "Personality Test (Interview)",
        ],
        score_scale: "Merit rank based on Mains + Interview (CSAT qualifying)",
        validity_note: "Valid for the single annual recruitment cycle.",
        official_url: "https://upsc.gov.in/",
        registration_url: "https://upsconline.nic.in/",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "gaokao",
        name: "Gaokao",
        aliases: &["national college entrance examination", "ncee"],
        exam_body: "Ministry of Education of the People's Republic of China & provincial education authorities",
        countries: &["CN"],
        target_level: &["ug"],
        sections: &[
            "Chinese",
            "Mathematics",
            "Foreign Language",
            "Elective/Track Subjects",
        ],
        score_scale: "Provincial total score scale (commonly 750 maximum)",
        validity_note: "Valid for undergraduate admission in the corresponding exam year.",
        official_url: "https://gaokao.chsi.com.cn/",
        registration_url: "https://gaokao.chsi.com.cn/",
        annual_url_rotates: true,
    },
    EntranceTestSpec {
        id: "csat_suneung",
        name: "CSAT Suneung",
        aliases: &["suneung", "college scholastic ability test", "korean csat"],
        exam_body: "Korea Institute for Curriculum and Evaluation (KICE)",
        countries: &["KR"],
        target_level: &["ug"],
        sections: &[
            "Korean",
            "Mathematics",
            "English",
            "Korean History",
            "Inquiry Subjects",
            "Second Foreign Language (optional)",
        ],
        score_scale: "Standard scores, percentiles, and 9-grade stanine ratings",
        validity_note: "Valid for university admission in the corresponding academic cycle.",
        official_url: "https://www.suneung.re.kr/",
        registration_url: "https://www.suneung.re.kr/",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "eju",
        name: "EJU",
        aliases: &["examination for japanese university admission", "jasso eju"],
        exam_body: "Japan Student Services Organization (JASSO)",
        countries: &["JP"],
        target_level: &["ug"],
        sections: &[
            "Japanese as a Foreign Language",
            "Science",
            "Japan and the World",
            "Mathematics",
        ],
        score_scale: "Scaled subject scores (Japanese 0–400 + Writing 0–50; other subjects 0–200 each)",
        validity_note: "Typically accepted by Japanese universities for 2 years.",
        official_url: "https://www.jasso.go.jp/en/ryugaku/eju/index.html",
        registration_url: "https://www.jasso.go.jp/en/ryugaku/eju/application/index.html",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "ucat",
        name: "UCAT",
        aliases: &["university clinical aptitude test", "ucat anz"],
        exam_body: "UCAT Consortium (UK & ANZ)",
        countries: &["UK", "AU", "NZ"],
        target_level: &["ug", "professional"],
        sections: &[
            "Verbal Reasoning",
            "Decision Making",
            "Quantitative Reasoning",
            "Situational Judgement",
        ],
        score_scale: "Cognitive subtests scaled 300–900 each; Situational Judgement Band 1–4",
        validity_note: "Valid only for the admission cycle in which the test is taken.",
        official_url: "https://www.ucat.ac.uk/",
        registration_url: "https://www.ucat.ac.uk/register/",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "testdaf",
        name: "TestDaF",
        aliases: &["test deutsch als fremdsprache"],
        exam_body: "TestDaF-Institut (g.a.s.t.)",
        countries: &["DE", "AT", "CH"],
        target_level: &["ug", "masters", "phd", "language"],
        sections: &["Reading", "Listening", "Writing", "Speaking"],
        score_scale: "TDN 3, TDN 4, TDN 5 per section (CEFR B2–C1)",
        validity_note: "TestDaF certificates do not expire officially; individual universities may request recent proficiency proof.",
        official_url: "https://www.testdaf.de/en/",
        registration_url: "https://www.testdaf.de/en/participants/the-digital-testdaf/registration/",
        annual_url_rotates: false,
    },
    EntranceTestSpec {
        id: "delf",
        name: "DELF",
        aliases: &[
            "diplome detudes en langue francaise",
            "delf b2",
            "delf dalf",
        ],
        exam_body: "France Éducation international (French Ministry of Education)",
        countries: &["FR", "BE", "CH", "CA", "GLOBAL"],
        target_level: &["ug", "masters", "phd", "language"],
        sections: &["Listening", "Reading", "Writing", "Speaking"],
        score_scale: "0–100 (minimum 50/100 overall and 5/25 per section to pass; CEFR A1–B2)",
        validity_note: "DELF diplomas are valid for life.",
        official_url: "https://www.france-education-international.fr/en/diplome/delf-tout-public",
        registration_url: "https://www.france-education-international.fr/en/centres-d-examen/liste",
        annual_url_rotates: false,
    },
];

/// Normalized scholarship record returned by `search_scholarships`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScholarshipRecord {
    /// Canonical lowercase slug identifier.
    pub id: String,
    /// Official scholarship program name.
    pub name: String,
    /// Administering agency, government, or foundation.
    pub provider: String,
    /// Host country or region code/name (e.g. `"US"`, `"UK"`, `"EU"`, `"DE"`).
    pub host_country: String,
    /// Eligible origin country/region codes (`"ANY"` means open internationally).
    pub origin_country: Vec<String>,
    /// Academic levels supported (`ug`, `masters`, `phd`, `postdoc`, `non_degree`).
    pub level: Vec<String>,
    /// Eligible academic fields (`"all"` for unrestricted programs).
    pub field: Vec<String>,
    /// Funding coverage category (e.g. `"full"`, `"partial"`).
    pub funding_type: String,
    /// Annual cycle or official portal deadline note (no stale hardcoded exact dates).
    pub deadline: Option<String>,
    /// Live open/closed status when verified; `None` for offline catalog records.
    pub open_now: Option<bool>,
    /// Commonly requested standardized or language exams.
    pub test_requirements: Vec<String>,
    /// Official scholarship portal URL.
    pub source_url: String,
    /// Optional ISO-8601 date of last live verification.
    pub last_checked: Option<String>,
}

/// Static official portal definition for a flagship scholarship program.
#[derive(Debug, Clone, Copy)]
pub struct ScholarshipPortalSpec {
    /// Canonical slug ID.
    pub id: &'static str,
    /// Official scholarship name.
    pub name: &'static str,
    /// Sponsoring body or government agency.
    pub provider: &'static str,
    /// Host country or region.
    pub host_country: &'static str,
    /// Eligible origin countries (`"ANY"` for global eligibility).
    pub origin_country: &'static [&'static str],
    /// Supported degree/study levels (`ug|masters|phd|postdoc|non_degree`).
    pub level: &'static [&'static str],
    /// Supported fields of study.
    pub field: &'static [&'static str],
    /// Funding type (`"full"` or `"partial"`).
    pub funding_type: &'static str,
    /// Timeless annual cycle note (verify exact date on official portal).
    pub deadline: &'static str,
    /// Typical test requirements.
    pub test_requirements: &'static [&'static str],
    /// Official government/foundation portal URL.
    pub source_url: &'static str,
}

impl From<&ScholarshipPortalSpec> for ScholarshipRecord {
    fn from(spec: &ScholarshipPortalSpec) -> Self {
        Self {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            provider: spec.provider.to_string(),
            host_country: spec.host_country.to_string(),
            origin_country: spec
                .origin_country
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            level: spec.level.iter().map(|s| (*s).to_string()).collect(),
            field: spec.field.iter().map(|s| (*s).to_string()).collect(),
            funding_type: spec.funding_type.to_string(),
            deadline: Some(spec.deadline.to_string()),
            open_now: None,
            test_requirements: spec
                .test_requirements
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            source_url: spec.source_url.to_string(),
            last_checked: None,
        }
    }
}

/// Exactly 12 official flagship scholarship portals.
pub const SCHOLARSHIP_PORTALS: &[ScholarshipPortalSpec] = &[
    ScholarshipPortalSpec {
        id: "fulbright",
        name: "Fulbright Foreign Student Program",
        provider: "U.S. Department of State (ECA) & Binational Commissions",
        host_country: "US",
        origin_country: &["ANY"],
        level: &["masters", "phd", "non_degree"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (varies by country commission; check official portal)",
        test_requirements: &["TOEFL iBT", "IELTS", "GRE"],
        source_url: "https://foreign.fulbrightonline.org/",
    },
    ScholarshipPortalSpec {
        id: "chevening",
        name: "Chevening Scholarships",
        provider: "UK Foreign, Commonwealth & Development Office (FCDO)",
        host_country: "UK",
        origin_country: &["ANY"],
        level: &["masters"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (check official portal for current window)",
        test_requirements: &["IELTS", "TOEFL iBT", "PTE Academic"],
        source_url: "https://www.chevening.org/scholarships/",
    },
    ScholarshipPortalSpec {
        id: "erasmus_mundus",
        name: "Erasmus Mundus Joint Masters",
        provider: "European Commission (EACEA)",
        host_country: "EU",
        origin_country: &["ANY"],
        level: &["masters"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (varies by consortium program; check catalog)",
        test_requirements: &["IELTS", "TOEFL iBT"],
        source_url: "https://www.eacea.ec.europa.eu/scholarships/erasmus-mundus-catalogue_en",
    },
    ScholarshipPortalSpec {
        id: "daad",
        name: "DAAD Scholarships",
        provider: "German Academic Exchange Service (DAAD)",
        host_country: "DE",
        origin_country: &["ANY"],
        level: &["masters", "phd", "postdoc", "non_degree"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (varies by program and country; check DAAD database)",
        test_requirements: &["TestDaF", "IELTS", "TOEFL iBT"],
        source_url: "https://www2.daad.de/deutschland/stipendium/datenbank/en/21148-scholarship-database/",
    },
    ScholarshipPortalSpec {
        id: "mext",
        name: "MEXT Scholarship (Monbukagakusho)",
        provider: "Ministry of Education, Culture, Sports, Science and Technology (Japan)",
        host_country: "JP",
        origin_country: &["ANY"],
        level: &["ug", "masters", "phd", "non_degree"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (embassy or university recommendation; check official portal)",
        test_requirements: &["EJU", "IELTS", "TOEFL iBT"],
        source_url: "https://www.studyinjapan.go.jp/en/planning/scholarships/mext-scholarships/",
    },
    ScholarshipPortalSpec {
        id: "csc",
        name: "Chinese Government Scholarship (CSC)",
        provider: "China Scholarship Council (CSC)",
        host_country: "CN",
        origin_country: &["ANY"],
        level: &["ug", "masters", "phd", "non_degree"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (check Campus China portal for Type A/B windows)",
        test_requirements: &["IELTS", "TOEFL iBT"],
        source_url: "https://www.campuschina.org/",
    },
    ScholarshipPortalSpec {
        id: "australia_awards",
        name: "Australia Awards Scholarships",
        provider: "Australian Department of Foreign Affairs and Trade (DFAT)",
        host_country: "AU",
        origin_country: &["INDO_PACIFIC", "AFRICA", "MIDDLE_EAST"],
        level: &["ug", "masters", "phd"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (varies by participating country; check official portal)",
        test_requirements: &["IELTS", "TOEFL iBT", "PTE Academic"],
        source_url: "https://www.dfat.gov.au/people-to-people/australia-awards/australia-awards-scholarships",
    },
    ScholarshipPortalSpec {
        id: "commonwealth",
        name: "Commonwealth Scholarships",
        provider: "Commonwealth Scholarship Commission (CSC UK)",
        host_country: "UK",
        origin_country: &["COMMONWEALTH"],
        level: &["masters", "phd"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (check CSC UK portal for current call)",
        test_requirements: &["IELTS", "TOEFL iBT"],
        source_url: "https://cscuk.fcdo.gov.uk/scholarships/",
    },
    ScholarshipPortalSpec {
        id: "iccr",
        name: "ICCR Scholarship Scheme",
        provider: "Indian Council for Cultural Relations (ICCR)",
        host_country: "IN",
        origin_country: &["ANY"],
        level: &["ug", "masters", "phd", "non_degree"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (check A2A portal for country-specific windows)",
        test_requirements: &["IELTS", "TOEFL iBT"],
        source_url: "https://a2ascholarships.iccr.gov.in/",
    },
    ScholarshipPortalSpec {
        id: "swiss_excellence",
        name: "Swiss Government Excellence Scholarships",
        provider: "Federal Commission for Scholarships for Foreign Students (FCS)",
        host_country: "CH",
        origin_country: &["ANY"],
        level: &["phd", "postdoc", "masters"],
        field: &["all", "arts", "research"],
        funding_type: "full",
        deadline: "Annual cycle (country-specific deadlines via Swiss embassies)",
        test_requirements: &["IELTS", "TOEFL iBT", "DELF", "TestDaF"],
        source_url: "https://www.sbfi.admin.ch/sbfi/en/home/education/scholarships-and-grants/swiss-government-excellence-scholarships.html",
    },
    ScholarshipPortalSpec {
        id: "gates_cambridge",
        name: "Gates Cambridge Scholarship",
        provider: "Gates Cambridge Trust (University of Cambridge)",
        host_country: "UK",
        origin_country: &["NON_UK"],
        level: &["masters", "phd"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (check Gates Cambridge timeline for US/international rounds)",
        test_requirements: &["IELTS", "TOEFL iBT"],
        source_url: "https://www.gatescambridge.org/",
    },
    ScholarshipPortalSpec {
        id: "knight_hennessy",
        name: "Knight-Hennessy Scholars",
        provider: "Stanford University",
        host_country: "US",
        origin_country: &["ANY"],
        level: &["masters", "phd"],
        field: &["all"],
        funding_type: "full",
        deadline: "Annual cycle (check official portal alongside Stanford degree deadline)",
        test_requirements: &["GRE", "GMAT Focus", "LSAT", "MCAT", "TOEFL iBT"],
        source_url: "https://knight-hennessy.stanford.edu/",
    },
];

/// EU Open Data Portal hub search API endpoint for Erasmus+ metadata (zero-key).
pub const ERASMUS_EUROPA_SEARCH_API_URL: &str = "https://data.europa.eu/api/hub/search/search";

/// European Commission Erasmus+ news RSS feed URL.
pub const ERASMUS_RSS_URL: &str = "https://erasmus-plus.ec.europa.eu/rss.xml";

/// Zero-key GOV.UK Content API endpoint for the UK Student visa page.
pub const UK_STUDENT_VISA_GOV_API_URL: &str = "https://www.gov.uk/api/content/student-visa";

/// Wikidata SPARQL endpoint used for public vs. private university classification.
pub const WIKIDATA_SPARQL_ENDPOINT: &str = "https://query.wikidata.org/sparql";

/// Static definition of a regional open higher-education registry (no token-gated registries).
#[derive(Debug, Clone, Copy)]
pub struct RegionalRegistrySpec {
    /// Canonical lowercase slug identifier.
    pub id: &'static str,
    /// Official registry name.
    pub name: &'static str,
    /// Region label (`Europe`, `North America`, `Oceania`, `South Asia`, `East/SE Asia`, `Africa`).
    pub region: &'static str,
    /// ISO-2 country codes or region code covered.
    pub countries: &'static [&'static str],
    /// Data access format (`api`, `csv`, `portal`).
    pub format: &'static str,
    /// Official public portal or API URL.
    pub official_url: &'static str,
    /// Concise zero-key access note.
    pub notes: &'static str,
}

/// Owned serializable representation of a [`RegionalRegistrySpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegionalRegistryRecord {
    /// Canonical lowercase slug identifier.
    pub id: String,
    /// Official registry name.
    pub name: String,
    /// Geographic region label.
    pub region: String,
    /// Covered country codes.
    pub countries: Vec<String>,
    /// Data access format (`api`, `csv`, `portal`).
    pub format: String,
    /// Official public portal or API URL.
    pub official_url: String,
    /// Concise zero-key access note.
    pub notes: String,
}

impl From<&RegionalRegistrySpec> for RegionalRegistryRecord {
    fn from(spec: &RegionalRegistrySpec) -> Self {
        Self {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            region: spec.region.to_string(),
            countries: spec.countries.iter().map(|s| (*s).to_string()).collect(),
            format: spec.format.to_string(),
            official_url: spec.official_url.to_string(),
            notes: spec.notes.to_string(),
        }
    }
}

/// Zero-key regional open university registries across all major world regions.
///
/// Deliberately omits token-gated registries such as DEQAR (Bearer token required).
pub const REGIONAL_UNIVERSITY_REGISTRIES: &[RegionalRegistrySpec] = &[
    RegionalRegistrySpec {
        id: "eter_eu",
        name: "ETER (European Tertiary Education Register)",
        region: "Europe",
        countries: &["EU", "EEA", "CH", "GB"],
        format: "portal",
        official_url: "https://www.eter-project.com/",
        notes: "Open European higher-education register; public dataset downloads (DEQAR skipped due to Bearer token requirement).",
    },
    RegionalRegistrySpec {
        id: "ipeds_us",
        name: "Urban Institute Education Data Portal (US IPEDS)",
        region: "North America",
        countries: &["US"],
        format: "api",
        official_url: "https://educationdata.urban.org/api/v1",
        notes: "Zero-key REST API exposing IPEDS directory, inst_control (public/private), admissions, and Scorecard net price.",
    },
    RegionalRegistrySpec {
        id: "cicic_ca",
        name: "CICIC (Canadian Information Centre for International Credentials)",
        region: "North America",
        countries: &["CA"],
        format: "portal",
        official_url: "https://www.cicic.ca/",
        notes: "Official directory of recognized post-secondary institutions across Canadian provinces and territories.",
    },
    RegionalRegistrySpec {
        id: "cricos_au",
        name: "CRICOS (Australia Commonwealth Register of Institutions and Courses)",
        region: "Oceania",
        countries: &["AU"],
        format: "csv",
        official_url: "https://data.gov.au/data/dataset/cricos",
        notes: "Public Australian government CRICOS CSV dataset listing institutions and courses approved for overseas students.",
    },
    RegionalRegistrySpec {
        id: "aishe_nirf_in",
        name: "AISHE / NIRF / data.gov.in (India)",
        region: "South Asia",
        countries: &["IN"],
        format: "portal",
        official_url: "https://aishe.gov.in/",
        notes: "Ministry of Education All India Survey on Higher Education alongside NIRF (nirfindia.org) and data.gov.in open datasets.",
    },
    RegionalRegistrySpec {
        id: "jasso_mext_jp",
        name: "JASSO / Study in Japan (MEXT)",
        region: "East/SE Asia",
        countries: &["JP"],
        format: "portal",
        official_url: "https://www.studyinjapan.go.jp/en/",
        notes: "Official Japanese government portal indexing accredited universities, programs, and scholarships.",
    },
    RegionalRegistrySpec {
        id: "aau_africa",
        name: "AAU (Association of African Universities)",
        region: "Africa",
        countries: &["AFRICA"],
        format: "portal",
        official_url: "https://aau.org/",
        notes: "Continental directory and network of accredited African higher-education institutions.",
    },
    RegionalRegistrySpec {
        id: "sarua_africa",
        name: "SARUA (Southern African Regional Universities Association)",
        region: "Africa",
        countries: &["ZA", "BW", "NA", "ZM", "ZW", "TZ", "MZ"],
        format: "portal",
        official_url: "https://sarua.africa/",
        notes: "Regional open registry and collaboration hub for public universities across Southern Africa (SADC).",
    },
];

/// Static specification for an international exchange or fellowship program.
#[derive(Debug, Clone, Copy)]
pub struct ExchangeProgramSpec {
    /// Canonical lowercase slug identifier.
    pub id: &'static str,
    /// Program name.
    pub name: &'static str,
    /// Administering agency or consortium.
    pub provider: &'static str,
    /// Target host region or ISO-2 country code.
    pub region: &'static str,
    /// Supported academic levels (`ug`, `masters`, `phd`, `postdoc`, `non_degree`).
    pub level: &'static [&'static str],
    /// Official program portal URL.
    pub official_url: &'static str,
    /// Concise summary / eligibility note.
    pub summary: &'static str,
}

/// Owned serializable representation of an [`ExchangeProgramSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExchangeProgramRecord {
    /// Canonical lowercase slug identifier.
    pub id: String,
    /// Program name.
    pub name: String,
    /// Administering agency or consortium.
    pub provider: String,
    /// Target host region or ISO-2 country code.
    pub region: String,
    /// Supported academic levels.
    pub level: Vec<String>,
    /// Official program portal URL.
    pub official_url: String,
    /// Concise summary / eligibility note.
    pub summary: String,
}

impl From<&ExchangeProgramSpec> for ExchangeProgramRecord {
    fn from(spec: &ExchangeProgramSpec) -> Self {
        Self {
            id: spec.id.to_string(),
            name: spec.name.to_string(),
            provider: spec.provider.to_string(),
            region: spec.region.to_string(),
            level: spec.level.iter().map(|s| (*s).to_string()).collect(),
            official_url: spec.official_url.to_string(),
            summary: spec.summary.to_string(),
        }
    }
}

/// Official international exchange programs and fellowships across UG, Masters, and PhD.
pub const EXCHANGE_PROGRAMS: &[ExchangeProgramSpec] = &[
    ExchangeProgramSpec {
        id: "erasmus_plus",
        name: "Erasmus+ Mobility & Exchange",
        provider: "European Commission (EACEA)",
        region: "EU",
        level: &["ug", "masters", "phd"],
        official_url: "https://erasmus-plus.ec.europa.eu/",
        summary: "EU flagship academic mobility, joint masters, and international credit exchange (paired with data.europa.eu hub metadata API & RSS).",
    },
    ExchangeProgramSpec {
        id: "fulbright_exchange",
        name: "Fulbright Foreign Student & Scholar Program",
        provider: "U.S. Department of State (ECA) & Binational Commissions",
        region: "US",
        level: &["masters", "phd", "postdoc", "non_degree"],
        official_url: "https://foreign.fulbrightonline.org/",
        summary: "Flagship bilateral academic exchange program supporting graduate study, research, and lecturing in the US and partner countries.",
    },
    ExchangeProgramSpec {
        id: "daad_exchange",
        name: "DAAD Academic Exchange & Fellowships",
        provider: "German Academic Exchange Service (DAAD)",
        region: "DE",
        level: &["ug", "masters", "phd", "postdoc", "non_degree"],
        official_url: "https://www.daad.de/en/",
        summary: "Comprehensive German scholarship and university exchange database covering study, research stays, and summer courses.",
    },
    ExchangeProgramSpec {
        id: "jet_programme",
        name: "JET Programme (Japan Exchange and Teaching)",
        provider: "CLAIR / MEXT / MOFA / MIC (Japan)",
        region: "JP",
        level: &["ug", "masters", "non_degree"],
        official_url: "https://jetprogramme.org/en/",
        summary: "Official Japanese government international exchange program placing graduates across schools and local governments.",
    },
    ExchangeProgramSpec {
        id: "chevening_fellowships",
        name: "Chevening Scholarships & Fellowships",
        provider: "UK Foreign, Commonwealth & Development Office (FCDO)",
        region: "UK",
        level: &["masters", "non_degree"],
        official_url: "https://www.chevening.org/",
        summary: "UK government international leadership awards covering one-year taught master's degrees and mid-career fellowships.",
    },
    ExchangeProgramSpec {
        id: "mitacs_globalink",
        name: "Mitacs Globalink Research Internship",
        provider: "Mitacs (Canada)",
        region: "CA",
        level: &["ug", "masters", "phd"],
        official_url: "https://www.mitacs.ca/our-programs/globalink-research-internship/",
        summary: "Competitive international research exchange placing undergraduate and graduate students at Canadian universities.",
    },
    ExchangeProgramSpec {
        id: "new_colombo_plan",
        name: "New Colombo Plan (Indo-Pacific Mobility)",
        provider: "Australian Department of Foreign Affairs and Trade (DFAT)",
        region: "AU",
        level: &["ug"],
        official_url: "https://www.dfat.gov.au/people-to-people/new-colombo-plan",
        summary: "Australian undergraduate study, internship, and mentorship mobility across the Indo-Pacific region.",
    },
    ExchangeProgramSpec {
        id: "aun_acts",
        name: "AUN-ACTS (ASEAN Credit Transfer System)",
        provider: "ASEAN University Network (AUN)",
        region: "SE_ASIA",
        level: &["ug", "masters"],
        official_url: "https://www.aunsec.org/",
        summary: "Southeast Asian student mobility and credit-transfer network linking leading ASEAN member universities.",
    },
    ExchangeProgramSpec {
        id: "intra_africa_mobility",
        name: "Intra-Africa Academic Mobility Scheme",
        provider: "European Commission & African Union",
        region: "AFRICA",
        level: &["masters", "phd"],
        official_url: "https://www.eacea.ec.europa.eu/grants/2021-2027/intra-africa-academic-mobility-scheme_en",
        summary: "Supports master's and doctoral student mobility and collaboration among African higher-education institutions.",
    },
    ExchangeProgramSpec {
        id: "campus_france_eiffel",
        name: "France Excellence Eiffel Scholarship",
        provider: "French Ministry for Europe and Foreign Affairs / Campus France",
        region: "FR",
        level: &["masters", "phd"],
        official_url: "https://www.campusfrance.org/en/eiffel-scholarship-program-of-excellence",
        summary: "Official French fellowship attracting top international master's and doctoral candidates to French institutions.",
    },
    ExchangeProgramSpec {
        id: "gks_korea",
        name: "Global Korea Scholarship (GKS)",
        provider: "NIIED (Ministry of Education, South Korea)",
        region: "KR",
        level: &["ug", "masters", "phd"],
        official_url: "https://www.studyinkorea.go.kr/",
        summary: "South Korean government scholarship and exchange pathway covering language training and full degree programs.",
    },
];

/// Static official student visa portal entry (no hardcoded stale fees or caps).
#[derive(Debug, Clone, Copy)]
pub struct StudentVisaPortalSpec {
    /// ISO-3166 alpha-2 country code or `"EU"`.
    pub country_code: &'static str,
    /// Country or region display name.
    pub country_name: &'static str,
    /// Official visa/permit name.
    pub visa_name: &'static str,
    /// Official government portal URL.
    pub official_url: &'static str,
    /// Secondary official government URL (e.g. DLI list, FRRO, Campus France).
    pub secondary_urls: &'static [&'static str],
    /// Optional zero-key structured JSON endpoint when officially published.
    pub live_json_api_url: Option<&'static str>,
    /// Concise timeless note (explicitly never hardcodes stale fees or caps).
    pub notes: &'static str,
}

/// Owned serializable representation of a [`StudentVisaPortalSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudentVisaPortal {
    /// ISO-3166 alpha-2 country code or `"EU"`.
    pub country_code: String,
    /// Country or region display name.
    pub country_name: String,
    /// Official visa/permit name.
    pub visa_name: String,
    /// Official government portal URL.
    pub official_url: String,
    /// Secondary official government URLs.
    pub secondary_urls: Vec<String>,
    /// Optional zero-key structured JSON endpoint when officially published.
    pub live_json_api_url: Option<String>,
    /// Concise timeless guidance note.
    pub notes: String,
}

impl From<&StudentVisaPortalSpec> for StudentVisaPortal {
    fn from(spec: &StudentVisaPortalSpec) -> Self {
        Self {
            country_code: spec.country_code.to_string(),
            country_name: spec.country_name.to_string(),
            visa_name: spec.visa_name.to_string(),
            official_url: spec.official_url.to_string(),
            secondary_urls: spec
                .secondary_urls
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            live_json_api_url: spec.live_json_api_url.map(str::to_string),
            notes: spec.notes.to_string(),
        }
    }
}

/// Official government student visa portals across major study destinations.
///
/// Deliberately omits volatile visa fees, financial proof thresholds, and work-hour caps;
/// always verify current rules directly on the linked official government portal.
pub const STUDENT_VISA_PORTALS: &[StudentVisaPortalSpec] = &[
    StudentVisaPortalSpec {
        country_code: "US",
        country_name: "United States",
        visa_name: "Student Visa (F-1 / M-1 / J-1)",
        official_url: "https://travel.state.gov/content/travel/en/us-visas/study/student-visa.html",
        secondary_urls: &["https://studyinthestates.dhs.gov/"],
        live_json_api_url: None,
        notes: "Verify current SEVIS requirements, fees, and interview wait times on travel.state.gov and studyinthestates.dhs.gov.",
    },
    StudentVisaPortalSpec {
        country_code: "GB",
        country_name: "United Kingdom",
        visa_name: "UK Student Visa",
        official_url: "https://www.gov.uk/student-visa",
        secondary_urls: &[],
        live_json_api_url: Some(UK_STUDENT_VISA_GOV_API_URL),
        notes: "Official GOV.UK Student visa guidance; supports live zero-key Content API JSON summary.",
    },
    StudentVisaPortalSpec {
        country_code: "CA",
        country_name: "Canada",
        visa_name: "Study Permit & DLI Verification",
        official_url: "https://www.canada.ca/en/immigration-refugees-citizenship/services/study-canada/study-permit.html",
        secondary_urls: &[
            "https://www.canada.ca/en/immigration-refugees-citizenship/services/study-canada/study-permit/prepare/designated-learning-institutions-list.html",
        ],
        live_json_api_url: None,
        notes: "Verify Designated Learning Institution (DLI) status, provincial attestation rules, and current fees on canada.ca.",
    },
    StudentVisaPortalSpec {
        country_code: "AU",
        country_name: "Australia",
        visa_name: "Student Visa (Subclass 500)",
        official_url: "https://immi.homeaffairs.gov.au/visas/getting-a-visa/visa-listing/student-500",
        secondary_urls: &[],
        live_json_api_url: None,
        notes: "Verify current Subclass 500 requirements, CoE, financial capacity, and fees directly on immi.homeaffairs.gov.au.",
    },
    StudentVisaPortalSpec {
        country_code: "DE",
        country_name: "Germany",
        visa_name: "National Visa for Studying",
        official_url: "https://digital.diplo.de/",
        secondary_urls: &[
            "https://www.make-it-in-germany.com/en/study-vocational-training/studies-in-germany/visa",
        ],
        live_json_api_url: None,
        notes: "Use the Consular Services Portal (digital.diplo.de) and Make it in Germany for official study visa rules.",
    },
    StudentVisaPortalSpec {
        country_code: "FR",
        country_name: "France",
        visa_name: "Long-Stay Student Visa (VLS-TS)",
        official_url: "https://france-visas.gouv.fr/en/student",
        secondary_urls: &["https://www.campusfrance.org/en"],
        live_json_api_url: None,
        notes: "Verify Études en France procedure and visa requirements on france-visas.gouv.fr and campusfrance.org.",
    },
    StudentVisaPortalSpec {
        country_code: "JP",
        country_name: "Japan",
        visa_name: "Student Status of Residence & Visa",
        official_url: "https://www.mofa.go.jp/j_info/visit/visa/",
        secondary_urls: &["https://www.moj.go.jp/isa/"],
        live_json_api_url: None,
        notes: "Verify Certificate of Eligibility (CoE) and visa procedures with MOFA and Immigration Services Agency of Japan.",
    },
    StudentVisaPortalSpec {
        country_code: "SG",
        country_name: "Singapore",
        visa_name: "Student's Pass (STP)",
        official_url: "https://www.ica.gov.sg/reside/STP/apply",
        secondary_urls: &[],
        live_json_api_url: None,
        notes: "Verify official SOLAR application steps, medical checks, and fees on ica.gov.sg.",
    },
    StudentVisaPortalSpec {
        country_code: "IN",
        country_name: "India",
        visa_name: "Student Visa & FRRO Registration",
        official_url: "https://indianvisaonline.gov.in/",
        secondary_urls: &[
            "https://www.studyinindia.gov.in/",
            "https://indianfrro.gov.in/",
        ],
        live_json_api_url: None,
        notes: "Verify Student Visa filing on indianvisaonline.gov.in, admissions on studyinindia.gov.in, and post-arrival registration on indianfrro.gov.in.",
    },
    StudentVisaPortalSpec {
        country_code: "EU",
        country_name: "European Union",
        visa_name: "EU Study Immigration Portal",
        official_url: "https://home-affairs.ec.europa.eu/policies/migration-and-asylum/eu-immigration-portal_en",
        secondary_urls: &["https://ec.europa.eu/immigration/"],
        live_json_api_url: None,
        notes: "Central European Commission portal linking to national student residence and visa authorities across EU Member States.",
    },
];
