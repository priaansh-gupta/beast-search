#![forbid(unsafe_code)]
//! Unified official government travel, visitor, remote-work, startup, investor,
//! work, student, and transit visa portal registry (`bs visas` / `bs travel visa`).
//!
//! Strictly links to **official government portals only** across 15 major
//! jurisdictions (`US`, `GB`, `CA`, `AU`, `EU`, `EE`, `ES`, `PT`, `DE`, `FR`,
//! `AE`, `MY`, `JP`, `SG`, `IN`) with host-suffix anti-spoofing validation via
//! [`is_official_gov_url`].
//!
//! Zero mandatory API keys. Never hardcodes volatile visa fees, income
//! thresholds, or annual caps. Supports live zero-key structured JSON summaries
//! from GOV.UK's Content API (`https://www.gov.uk/api/content/<slug>`).

use std::collections::HashSet;
use std::fmt;
use std::str::FromStr;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use url::{Host, Url};

use crate::types::{PlatformDiagnostic, SocialError, SocialResult};
use crate::util::{api_get, strip_html_tags, truncate_chars};

/// Standard disclaimer emitted on every [`VisaReport`].
pub const VISA_DISCLAIMER: &str = "Official government portals only. Fees, processing times, financial thresholds, and intake caps change frequently and are deliberately omitted; always verify current requirements on the linked official portal.";

/// Visa / entry pathway category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum VisaType {
    /// Short-stay tourism / leisure visitor entry.
    Tourist,
    /// Short-stay business visitor entry.
    Business,
    /// Dedicated remote-work / digital nomad visa (or explicit note if none exists).
    DigitalNomad,
    /// Founder / startup / entrepreneur visa or parole pathway.
    Startup,
    /// Investor residence or immigrant investor pathway.
    Investor,
    /// Sponsored or skilled employment visa / work permit.
    Work,
    /// Academic study visa / study permit.
    Student,
    /// Airport or land transit visa.
    Transit,
}

impl VisaType {
    /// All supported [`VisaType`] variants in canonical order.
    #[must_use]
    pub const fn all() -> &'static [Self] {
        &[
            Self::Tourist,
            Self::Business,
            Self::DigitalNomad,
            Self::Startup,
            Self::Investor,
            Self::Work,
            Self::Student,
            Self::Transit,
        ]
    }

    /// Canonical kebab-case identifier.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tourist => "tourist",
            Self::Business => "business",
            Self::DigitalNomad => "digital-nomad",
            Self::Startup => "startup",
            Self::Investor => "investor",
            Self::Work => "work",
            Self::Student => "student",
            Self::Transit => "transit",
        }
    }

    /// Parses a user-supplied visa type slug or common alias.
    #[must_use]
    pub fn parse(input: &str) -> Option<Self> {
        let norm = input.trim().to_ascii_lowercase().replace(['_', ' '], "-");
        match norm.as_str() {
            "tourist" | "tourism" | "visitor" | "visit" => Some(Self::Tourist),
            "business" | "biz" => Some(Self::Business),
            "digital-nomad" | "digitalnomad" | "dnv" | "nomad" | "remote-work" | "telework" => {
                Some(Self::DigitalNomad)
            }
            "startup" | "start-up" | "founder" | "entrepreneur" => Some(Self::Startup),
            "investor" | "investment" | "golden-visa" => Some(Self::Investor),
            "work" | "employment" | "skilled-worker" => Some(Self::Work),
            "student" | "study" | "education" => Some(Self::Student),
            "transit" | "airside" => Some(Self::Transit),
            _ => None,
        }
    }
}

impl fmt::Display for VisaType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for VisaType {
    type Err = SocialError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s).ok_or_else(|| {
            SocialError::InvalidInput(format!(
                "unknown visa type '{s}'; expected one of: tourist, business, digital-nomad, startup, investor, work, student, transit"
            ))
        })
    }
}

/// Static compile-time specification for an official government visa portal entry.
#[derive(Debug, Clone, Copy)]
struct VisaPortalSpec {
    country_iso2: &'static str,
    country_name: &'static str,
    visa_type: VisaType,
    program_name: &'static str,
    official_url: &'static str,
    allowed_suffixes: &'static [&'static str],
    json_api_url: Option<&'static str>,
    biometrics_note: &'static str,
    notes: &'static str,
    has_pathway: bool,
}

/// Owned serializable record for an official government visa portal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisaPortalRecord {
    /// ISO-3166 alpha-2 country code (or `"EU"` for European Union / Schengen).
    pub country_iso2: String,
    /// Human-readable country or region name.
    pub country_name: String,
    /// Visa / pathway category.
    pub visa_type: VisaType,
    /// Official program or route name.
    pub program_name: String,
    /// Official HTTPS government portal URL.
    pub official_url: String,
    /// Allowlisted domain suffixes for anti-spoofing verification.
    pub allowed_suffixes: Vec<String>,
    /// Optional zero-key structured JSON API URL (e.g. GOV.UK Content API).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub json_api_url: Option<String>,
    /// Concise guidance on whether biometrics/in-person verification typically apply.
    pub biometrics_note: String,
    /// Timeless guidance note (zero hardcoded stale fees or caps).
    pub notes: String,
    /// `true` if a dedicated official pathway exists; `false` when honestly absent or closed.
    pub has_pathway: bool,
}

impl From<&VisaPortalSpec> for VisaPortalRecord {
    fn from(spec: &VisaPortalSpec) -> Self {
        Self {
            country_iso2: spec.country_iso2.to_string(),
            country_name: spec.country_name.to_string(),
            visa_type: spec.visa_type,
            program_name: spec.program_name.to_string(),
            official_url: spec.official_url.to_string(),
            allowed_suffixes: spec
                .allowed_suffixes
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
            json_api_url: spec.json_api_url.map(str::to_string),
            biometrics_note: spec.biometrics_note.to_string(),
            notes: spec.notes.to_string(),
            has_pathway: spec.has_pathway,
        }
    }
}

/// Query parameters for [`search_visas`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisaLookupQuery {
    /// Country name, ISO-2 code, or common alias (e.g. `"US"`, `"UK"`, `"Spain"`, `"EU"`).
    pub country: String,
    /// Optional filter for a specific [`VisaType`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub visa_type: Option<VisaType>,
    /// When `true`, fetch live JSON summaries where an official zero-key API is published.
    #[serde(default)]
    pub fetch_live: bool,
}

impl VisaLookupQuery {
    /// Creates a new lookup query for a country without live fetching.
    #[must_use]
    pub fn new(country: impl Into<String>) -> Self {
        Self {
            country: country.into(),
            visa_type: None,
            fetch_live: false,
        }
    }
}

/// Live summary returned from an official government structured JSON API (e.g. GOV.UK).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisaLiveSummary {
    /// Official government portal URL associated with this summary.
    pub official_url: String,
    /// Status string: `"ok"`, `"unavailable"`, `"captcha_blocked"`, `"unsupported"`, or `"skipped"`.
    pub status: String,
    /// Page title from the official API, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Short description from the official API, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Upstream `public_updated_at` / last-updated timestamp, when available.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// Official government departments/organisations listed by the API.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub organisations: Vec<String>,
    /// Timestamp/date when this summary was checked.
    pub last_checked: String,
}

/// Aggregated visa report returned by [`search_visas`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VisaReport {
    /// Canonical ISO-2 code (or `"EU"`).
    pub country_iso2: String,
    /// Canonical country or region name.
    pub country_name: String,
    /// Distinct visa categories present in `portals`.
    pub visa_types: Vec<VisaType>,
    /// Matching official government portal records.
    pub portals: Vec<VisaPortalRecord>,
    /// Aggregate live-check status when `fetch_live` was requested.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_status: Option<String>,
    /// Live API summaries fetched (empty when `fetch_live` is `false`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub live_summaries: Vec<VisaLiveSummary>,
    /// Non-fatal diagnostics (e.g. WAF/CAPTCHA block or upstream outage).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<PlatformDiagnostic>,
    /// Date/timestamp when this report was produced.
    pub last_checked: String,
    /// Reminder to verify volatile fees/caps on the official portal.
    pub disclaimer: String,
}

/// Allowlisted official government visa portals across 15 major jurisdictions.
///
/// Deliberately omits volatile visa fees, income minimums, and annual intake caps.
const VISA_PORTALS: &[VisaPortalSpec] = &[
    // -------------------------------------------------------------------------
    // United States (US) — .gov
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "US",
        country_name: "United States",
        visa_type: VisaType::Tourist,
        program_name: "B-2 Visitor Visa (Tourism)",
        official_url: "https://travel.state.gov/content/travel/en/us-visas/tourism-visit/visitor.html",
        allowed_suffixes: &[".gov"],
        json_api_url: None,
        biometrics_note: "Consular interview and fingerprints typically required for non-Visa Waiver applicants.",
        notes: "Verify ESTA eligibility (VWP) or B-2 application steps and interview wait times on travel.state.gov.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "US",
        country_name: "United States",
        visa_type: VisaType::Business,
        program_name: "B-1 Business Visitor Visa",
        official_url: "https://travel.state.gov/content/travel/en/us-visas/tourism-visit/visitor.html",
        allowed_suffixes: &[".gov"],
        json_api_url: None,
        biometrics_note: "Consular interview and fingerprints typically required unless eligible for waiver/ESTA.",
        notes: "Covers permitted short-term business meetings/conferences; does not authorize US-source employment.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "US",
        country_name: "United States",
        visa_type: VisaType::DigitalNomad,
        program_name: "No Standalone Digital Nomad Visa",
        official_url: "https://travel.state.gov/content/travel/en/us-visas/other-visa-categories.html",
        allowed_suffixes: &[".gov"],
        json_api_url: None,
        biometrics_note: "Standard consular biometrics apply to alternative nonimmigrant/immigrant visa categories.",
        notes: "The US has no dedicated digital nomad visa; evaluate permitted B-1/B-2 activities or O-1/E-2/L-1A/IER pathways on official portals.",
        has_pathway: false,
    },
    VisaPortalSpec {
        country_iso2: "US",
        country_name: "United States",
        visa_type: VisaType::Startup,
        program_name: "International Entrepreneur Rule (IER) Parole",
        official_url: "https://www.uscis.gov/humanitarian/humanitarian-parole/international-entrepreneur-rule",
        allowed_suffixes: &[".gov"],
        json_api_url: None,
        biometrics_note: "USCIS biometrics appointment is typically required as part of parole adjudication.",
        notes: "Discretionary parole (not a visa) for qualifying startup founders; confirm current rules and thresholds on uscis.gov.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "US",
        country_name: "United States",
        visa_type: VisaType::Investor,
        program_name: "EB-5 Immigrant Investor / E-2 Treaty Investor",
        official_url: "https://www.uscis.gov/working-in-the-united-states/permanent-workers/eb-5-immigrant-investor-program",
        allowed_suffixes: &[".gov"],
        json_api_url: None,
        biometrics_note: "Biometrics required during adjustment of status or consular immigrant visa processing.",
        notes: "Confirm current investment thresholds, treaty-country eligibility (E-2), and visa bulletin status on uscis.gov and travel.state.gov.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "US",
        country_name: "United States",
        visa_type: VisaType::Work,
        program_name: "Temporary & Permanent Employment Visas (H-1B / O-1 / L-1)",
        official_url: "https://www.uscis.gov/working-in-the-united-states",
        allowed_suffixes: &[".gov"],
        json_api_url: None,
        biometrics_note: "Consular interview and fingerprints required for visa stamping abroad; biometrics vary for USCIS filings.",
        notes: "Employer sponsorship generally required; check current filing rules, caps, and eligibility on uscis.gov.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "US",
        country_name: "United States",
        visa_type: VisaType::Student,
        program_name: "Student Visa (F-1 / M-1 / J-1)",
        official_url: "https://travel.state.gov/content/travel/en/us-visas/study/student-visa.html",
        allowed_suffixes: &[".gov"],
        json_api_url: None,
        biometrics_note: "Consular interview and fingerprints typically required for first-time F/M/J applicants.",
        notes: "Verify SEVIS requirements and institutional sponsorship directly on travel.state.gov.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "US",
        country_name: "United States",
        visa_type: VisaType::Transit,
        program_name: "C-1 Transit Visa",
        official_url: "https://travel.state.gov/content/travel/en/us-visas/other-visa-categories/transit.html",
        allowed_suffixes: &[".gov"],
        json_api_url: None,
        biometrics_note: "Consular interview and fingerprints required for non-exempt travelers transiting US airports.",
        notes: "Most travelers transiting through the US require a transit visa, valid B-1/B-2 visa, or ESTA authorization.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // United Kingdom (GB) — .gov.uk (Zero-key Content API JSON)
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "GB",
        country_name: "United Kingdom",
        visa_type: VisaType::Tourist,
        program_name: "Standard Visitor Visa",
        official_url: "https://www.gov.uk/standard-visitor",
        allowed_suffixes: &[".gov.uk"],
        json_api_url: Some("https://www.gov.uk/api/content/standard-visitor"),
        biometrics_note: "Fingerprints and photo at a visa application centre (or UK Immigration: ID Check app where eligible).",
        notes: "Supports live GOV.UK Content API summary. Check whether an ETA or visa is required for your nationality.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "GB",
        country_name: "United Kingdom",
        visa_type: VisaType::Business,
        program_name: "Standard Visitor (Business Activities)",
        official_url: "https://www.gov.uk/standard-visitor/visit-on-business",
        allowed_suffixes: &[".gov.uk"],
        json_api_url: Some("https://www.gov.uk/api/content/standard-visitor"),
        biometrics_note: "Fingerprints and photo at a visa application centre (or digital ID check app where eligible).",
        notes: "Permits specific business activities (meetings, conferences, site visits); confirm permitted scope on gov.uk.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "GB",
        country_name: "United Kingdom",
        visa_type: VisaType::DigitalNomad,
        program_name: "No Standalone Digital Nomad Visa",
        official_url: "https://www.gov.uk/standard-visitor",
        allowed_suffixes: &[".gov.uk"],
        json_api_url: Some("https://www.gov.uk/api/content/standard-visitor"),
        biometrics_note: "Biometrics requirements follow the underlying visitor or work route selected.",
        notes: "The UK has no standalone digital nomad visa. Standard Visitor rules restrict working; verify permitted remote activities on gov.uk.",
        has_pathway: false,
    },
    VisaPortalSpec {
        country_iso2: "GB",
        country_name: "United Kingdom",
        visa_type: VisaType::Startup,
        program_name: "Innovator Founder Visa",
        official_url: "https://www.gov.uk/innovator-founder-visa",
        allowed_suffixes: &[".gov.uk"],
        json_api_url: Some("https://www.gov.uk/api/content/innovator-founder-visa"),
        biometrics_note: "Biometrics via visa application centre or UK Immigration: ID Check app.",
        notes: "Requires endorsement from an approved UK endorsing body. Supports live GOV.UK Content API summary.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "GB",
        country_name: "United Kingdom",
        visa_type: VisaType::Investor,
        program_name: "Tier 1 (Investor) Closed",
        official_url: "https://www.gov.uk/tier-1-investor",
        allowed_suffixes: &[".gov.uk"],
        json_api_url: Some("https://www.gov.uk/api/content/tier-1-investor"),
        biometrics_note: "Not applicable for new applicants; existing holders follow extension/settlement biometrics rules.",
        notes: "Closed to new applicants. Founders should review the Innovator Founder or Global Talent routes on gov.uk.",
        has_pathway: false,
    },
    VisaPortalSpec {
        country_iso2: "GB",
        country_name: "United Kingdom",
        visa_type: VisaType::Work,
        program_name: "Skilled Worker Visa",
        official_url: "https://www.gov.uk/skilled-worker-visa",
        allowed_suffixes: &[".gov.uk"],
        json_api_url: Some("https://www.gov.uk/api/content/skilled-worker-visa"),
        biometrics_note: "Biometrics via visa application centre or UK Immigration: ID Check app.",
        notes: "Requires a Certificate of Sponsorship from a licensed UK employer. Check current eligible occupations on gov.uk.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "GB",
        country_name: "United Kingdom",
        visa_type: VisaType::Student,
        program_name: "UK Student Visa",
        official_url: "https://www.gov.uk/student-visa",
        allowed_suffixes: &[".gov.uk"],
        json_api_url: Some("https://www.gov.uk/api/content/student-visa"),
        biometrics_note: "Biometrics via visa application centre or UK Immigration: ID Check app.",
        notes: "Requires a Confirmation of Acceptance for Studies (CAS). Supports live GOV.UK Content API summary.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "GB",
        country_name: "United Kingdom",
        visa_type: VisaType::Transit,
        program_name: "Transit Visa (DATV / Visitor in Transit)",
        official_url: "https://www.gov.uk/transit-visa",
        allowed_suffixes: &[".gov.uk"],
        json_api_url: Some("https://www.gov.uk/api/content/transit-visa"),
        biometrics_note: "Fingerprints and photo at a visa application centre when a transit visa is required.",
        notes: "Check exemptions and whether you need a Direct Airside or Visitor in Transit visa on gov.uk.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // Canada (CA) — .gc.ca / .ca
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "CA",
        country_name: "Canada",
        visa_type: VisaType::Tourist,
        program_name: "Visitor Visa (TRV) / eTA",
        official_url: "https://www.canada.ca/en/immigration-refugees-citizenship/services/visit-canada.html",
        allowed_suffixes: &[".gc.ca", ".ca"],
        json_api_url: None,
        biometrics_note: "Fingerprints and photo at a VAC generally required for TRV applicants (unless exempt or previously given).",
        notes: "Check whether your nationality requires a visitor visa (TRV) or Electronic Travel Authorization (eTA) on canada.ca.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "CA",
        country_name: "Canada",
        visa_type: VisaType::Business,
        program_name: "Business Visitor",
        official_url: "https://www.canada.ca/en/immigration-refugees-citizenship/services/visit-canada/business.html",
        allowed_suffixes: &[".gc.ca", ".ca"],
        json_api_url: None,
        biometrics_note: "Biometrics follow standard visitor visa rules if a TRV is required.",
        notes: "For short-term international business activities without entering the Canadian labour market.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "CA",
        country_name: "Canada",
        visa_type: VisaType::DigitalNomad,
        program_name: "Digital Nomad Guidance (Visitor Status Remote Work)",
        official_url: "https://www.canada.ca/en/immigration-refugees-citizenship/campaigns/tech-talent.html",
        allowed_suffixes: &[".gc.ca", ".ca"],
        json_api_url: None,
        biometrics_note: "Follows standard visitor visa/eTA biometrics rules for your nationality.",
        notes: "Remote workers employed by foreign employers may enter under visitor status without a work permit; confirm current IRCC guidance on canada.ca.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "CA",
        country_name: "Canada",
        visa_type: VisaType::Startup,
        program_name: "Start-Up Visa (SUV) Program",
        official_url: "https://www.canada.ca/en/immigration-refugees-citizenship/services/immigrate-canada/start-visa.html",
        allowed_suffixes: &[".gc.ca", ".ca"],
        json_api_url: None,
        biometrics_note: "Biometrics required as part of permanent residence / work permit application.",
        notes: "Check current IRCC intake status, pauses, or priority rules directly on canada.ca before applying.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "CA",
        country_name: "Canada",
        visa_type: VisaType::Investor,
        program_name: "Provincial Nominee Program (PNP) Entrepreneur Streams",
        official_url: "https://www.canada.ca/en/immigration-refugees-citizenship/services/immigrate-canada/provincial-nominees.html",
        allowed_suffixes: &[".gc.ca", ".ca"],
        json_api_url: None,
        biometrics_note: "Biometrics required for federal permanent residence stage after provincial nomination.",
        notes: "Investor and entrepreneur streams vary by province/territory; check each province's current intake status.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "CA",
        country_name: "Canada",
        visa_type: VisaType::Work,
        program_name: "Work Permits & Express Entry",
        official_url: "https://www.canada.ca/en/immigration-refugees-citizenship/services/work-canada.html",
        allowed_suffixes: &[".gc.ca", ".ca"],
        json_api_url: None,
        biometrics_note: "Biometrics required for most first-time work permit applicants.",
        notes: "Verify LMIA requirements, open work permit eligibility, and current Express Entry rules on canada.ca.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "CA",
        country_name: "Canada",
        visa_type: VisaType::Student,
        program_name: "Study Permit & DLI Verification",
        official_url: "https://www.canada.ca/en/immigration-refugees-citizenship/services/study-canada/study-permit.html",
        allowed_suffixes: &[".gc.ca", ".ca"],
        json_api_url: None,
        biometrics_note: "Biometrics generally required for initial study permit applications.",
        notes: "Confirm Designated Learning Institution (DLI) status and current provincial attestation rules on canada.ca.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "CA",
        country_name: "Canada",
        visa_type: VisaType::Transit,
        program_name: "Transit Visa",
        official_url: "https://www.canada.ca/en/immigration-refugees-citizenship/services/visit-canada/transit.html",
        allowed_suffixes: &[".gc.ca", ".ca"],
        json_api_url: None,
        biometrics_note: "Biometrics generally required unless exempt under Transit Without Visa or China Transit rules.",
        notes: "Check whether you need a transit visa or eTA when connecting through a Canadian airport.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // Australia (AU) — .gov.au
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "AU",
        country_name: "Australia",
        visa_type: VisaType::Tourist,
        program_name: "Visitor Visa (Subclass 600 / 601 / 651)",
        official_url: "https://immi.homeaffairs.gov.au/visas/getting-a-visa/visa-listing/visitor-600",
        allowed_suffixes: &[".gov.au"],
        json_api_url: None,
        biometrics_note: "Biometrics may be requested at an Australian Biometrics Collection Centre depending on nationality.",
        notes: "Confirm ETA (601), eVisitor (651), or Visitor (600) eligibility directly on immi.homeaffairs.gov.au.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AU",
        country_name: "Australia",
        visa_type: VisaType::Business,
        program_name: "Visitor Visa — Business Visitor Stream (Subclass 600)",
        official_url: "https://immi.homeaffairs.gov.au/visas/getting-a-visa/visa-listing/visitor-600/business-visitor-stream",
        allowed_suffixes: &[".gov.au"],
        json_api_url: None,
        biometrics_note: "Biometrics may be requested depending on passport and country of application.",
        notes: "Covers short-term business visits, conferences, and negotiations; excludes paid work in Australia.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AU",
        country_name: "Australia",
        visa_type: VisaType::DigitalNomad,
        program_name: "No Standalone DNV (see Working Holiday 417 / 462)",
        official_url: "https://immi.homeaffairs.gov.au/visas/getting-a-visa/visa-listing/work-holiday-417",
        allowed_suffixes: &[".gov.au"],
        json_api_url: None,
        biometrics_note: "Biometrics may be requested depending on application country.",
        notes: "Australia does not offer a dedicated digital nomad visa; eligible nationalities/ages may review Subclass 417/462 rules on Home Affairs.",
        has_pathway: false,
    },
    VisaPortalSpec {
        country_iso2: "AU",
        country_name: "Australia",
        visa_type: VisaType::Startup,
        program_name: "National Innovation Visa / Business Routes",
        official_url: "https://immi.homeaffairs.gov.au/visas/working-in-australia",
        allowed_suffixes: &[".gov.au"],
        json_api_url: None,
        biometrics_note: "Biometrics and health checks may apply during visa processing.",
        notes: "Check current startup/innovation pathway availability directly on immi.homeaffairs.gov.au.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AU",
        country_name: "Australia",
        visa_type: VisaType::Investor,
        program_name: "Business Innovation & Investment (Subclass 188 / 888)",
        official_url: "https://immi.homeaffairs.gov.au/visas/getting-a-visa/visa-listing/business-innovation-and-investment-188",
        allowed_suffixes: &[".gov.au"],
        json_api_url: None,
        biometrics_note: "Existing Subclass 188 holders follow permanent Subclass 888 processing requirements.",
        notes: "New Subclass 188 applications have closed; check immi.homeaffairs.gov.au for current successor investor/innovation pathways.",
        has_pathway: false,
    },
    VisaPortalSpec {
        country_iso2: "AU",
        country_name: "Australia",
        visa_type: VisaType::Work,
        program_name: "Skilled & Employer-Sponsored Visas",
        official_url: "https://immi.homeaffairs.gov.au/visas/working-in-australia",
        allowed_suffixes: &[".gov.au"],
        json_api_url: None,
        biometrics_note: "Biometrics and medical examinations may be required depending on occupation and location.",
        notes: "Verify current occupation lists and sponsorship streams on immi.homeaffairs.gov.au.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AU",
        country_name: "Australia",
        visa_type: VisaType::Student,
        program_name: "Student Visa (Subclass 500)",
        official_url: "https://immi.homeaffairs.gov.au/visas/getting-a-visa/visa-listing/student-500",
        allowed_suffixes: &[".gov.au"],
        json_api_url: None,
        biometrics_note: "Biometrics may be requested depending on citizenship and country of lodgement.",
        notes: "Verify Confirmation of Enrolment (CoE) and current genuine student requirements on immi.homeaffairs.gov.au.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AU",
        country_name: "Australia",
        visa_type: VisaType::Transit,
        program_name: "Transit Visa (Subclass 771)",
        official_url: "https://immi.homeaffairs.gov.au/visas/getting-a-visa/visa-listing/transit-771",
        allowed_suffixes: &[".gov.au"],
        json_api_url: None,
        biometrics_note: "Biometrics may be requested for non-exempt transit travelers.",
        notes: "Check transit-without-visa eligibility for your nationality on immi.homeaffairs.gov.au.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // European Union / Schengen (EU) — .europa.eu
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "EU",
        country_name: "European Union (Schengen)",
        visa_type: VisaType::Tourist,
        program_name: "Schengen Short-Stay Visa (Type C)",
        official_url: "https://home-affairs.ec.europa.eu/policies/schengen-borders-and-visa/visa-policy_en",
        allowed_suffixes: &[".europa.eu"],
        json_api_url: None,
        biometrics_note: "VIS fingerprints and photo required at consulate or authorised VAC (generally reused for 59 months).",
        notes: "Verify Schengen visa requirements and Entry/Exit System (EES) status on home-affairs.ec.europa.eu.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EU",
        country_name: "European Union (Schengen)",
        visa_type: VisaType::Business,
        program_name: "Schengen Short-Stay Business Visa",
        official_url: "https://home-affairs.ec.europa.eu/policies/schengen-borders-and-visa/visa-policy_en",
        allowed_suffixes: &[".europa.eu"],
        json_api_url: None,
        biometrics_note: "VIS fingerprints and photo collected through the main destination member state's consulate/VAC.",
        notes: "Apply through the Schengen state that is the main destination of the business trip.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EU",
        country_name: "European Union (Schengen)",
        visa_type: VisaType::DigitalNomad,
        program_name: "Member-State National Digital Nomad Visas Only",
        official_url: "https://home-affairs.ec.europa.eu/policies/migration-and-asylum/eu-immigration-portal_en",
        allowed_suffixes: &[".europa.eu"],
        json_api_url: None,
        biometrics_note: "Biometrics are set by each individual EU member state's national visa process.",
        notes: "There is no single EU-wide digital nomad visa; query individual member states (e.g. EE, ES, PT).",
        has_pathway: false,
    },
    VisaPortalSpec {
        country_iso2: "EU",
        country_name: "European Union (Schengen)",
        visa_type: VisaType::Startup,
        program_name: "EU Immigration Portal — Member-State Startup Pathways",
        official_url: "https://home-affairs.ec.europa.eu/policies/migration-and-asylum/eu-immigration-portal_en",
        allowed_suffixes: &[".europa.eu"],
        json_api_url: None,
        biometrics_note: "Residence permit biometrics are handled by the host member state.",
        notes: "Central directory linking to national entrepreneur and startup residence portals across EU Member States.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EU",
        country_name: "European Union (Schengen)",
        visa_type: VisaType::Investor,
        program_name: "EU Immigration Portal — National Investor Rules",
        official_url: "https://home-affairs.ec.europa.eu/policies/migration-and-asylum/eu-immigration-portal_en",
        allowed_suffixes: &[".europa.eu"],
        json_api_url: None,
        biometrics_note: "Handled directly by the host member state.",
        notes: "Investor residence rules vary significantly across EU Member States; always confirm current availability nationally.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EU",
        country_name: "European Union (Schengen)",
        visa_type: VisaType::Work,
        program_name: "EU Blue Card Network",
        official_url: "https://home-affairs.ec.europa.eu/policies/migration-and-asylum/eu-immigration-portal_en",
        allowed_suffixes: &[".europa.eu"],
        json_api_url: None,
        biometrics_note: "National immigration offices collect biometrics for the residence permit card.",
        notes: "Check national salary thresholds and qualification rules via the EU Immigration Portal.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EU",
        country_name: "European Union (Schengen)",
        visa_type: VisaType::Student,
        program_name: "EU Study Immigration Portal",
        official_url: "https://home-affairs.ec.europa.eu/policies/migration-and-asylum/eu-immigration-portal_en",
        allowed_suffixes: &[".europa.eu"],
        json_api_url: None,
        biometrics_note: "National consulate and host member-state residence office biometrics apply.",
        notes: "Links to official national student visa and residence authorities across EU Member States.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EU",
        country_name: "European Union (Schengen)",
        visa_type: VisaType::Transit,
        program_name: "Schengen Airport Transit Visa (Type A)",
        official_url: "https://home-affairs.ec.europa.eu/policies/schengen-borders-and-visa/visa-policy_en",
        allowed_suffixes: &[".europa.eu"],
        json_api_url: None,
        biometrics_note: "VIS biometrics apply when a Type A transit visa is required.",
        notes: "Confirm whether your nationality or existing visas exempt you from Airport Transit Visa requirements.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // Estonia (EE) — .gov.ee / .ee
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "EE",
        country_name: "Estonia",
        visa_type: VisaType::Tourist,
        program_name: "Schengen Short-Stay Visa (Type C)",
        official_url: "https://www.politsei.ee/en/instructions/short-stay-c-visa",
        allowed_suffixes: &[".gov.ee", ".ee"],
        json_api_url: None,
        biometrics_note: "Fingerprints collected at Estonian embassy or authorised visa centre.",
        notes: "Standard Schengen short-stay entry rules apply.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EE",
        country_name: "Estonia",
        visa_type: VisaType::Business,
        program_name: "e-Residency & Short-Stay Business Visa",
        official_url: "https://www.e-resident.gov.ee/",
        allowed_suffixes: &[".gov.ee", ".ee"],
        json_api_url: None,
        biometrics_note: "Biometrics required both for e-Residency digital ID card pickup and for any Schengen visa.",
        notes: "e-Residency provides digital business identity only; it is NOT a travel visa or residence permit.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EE",
        country_name: "Estonia",
        visa_type: VisaType::DigitalNomad,
        program_name: "Estonia Digital Nomad Visa",
        official_url: "https://www.e-resident.gov.ee/nomadvisa/",
        allowed_suffixes: &[".gov.ee", ".ee"],
        json_api_url: None,
        biometrics_note: "In-person submission and biometrics at an Estonian embassy/consulate or Police and Border Guard Board.",
        notes: "Verify current remote-work proof and income criteria directly on e-resident.gov.ee and politsei.ee.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EE",
        country_name: "Estonia",
        visa_type: VisaType::Startup,
        program_name: "Estonia Startup Visa",
        official_url: "https://www.politsei.ee/en/instructions/temporary-residence-permit-for-enterprise",
        allowed_suffixes: &[".gov.ee", ".ee"],
        json_api_url: None,
        biometrics_note: "Biometrics captured during temporary residence permit or long-stay D-visa application.",
        notes: "Requires Startup Committee approval; check current steps on politsei.ee.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EE",
        country_name: "Estonia",
        visa_type: VisaType::Work,
        program_name: "Long-Stay (Type D) Visa & Residence Permit for Employment",
        official_url: "https://www.politsei.ee/en/instructions/working-in-estonia-for-a-foreigner",
        allowed_suffixes: &[".gov.ee", ".ee"],
        json_api_url: None,
        biometrics_note: "Fingerprints and photo collected at PBGB service office or embassy.",
        notes: "Check employer registration and quota rules on politsei.ee.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "EE",
        country_name: "Estonia",
        visa_type: VisaType::Student,
        program_name: "Temporary Residence Permit for Study",
        official_url: "https://www.politsei.ee/en/instructions/temporary-residence-permit-for-studying",
        allowed_suffixes: &[".gov.ee", ".ee"],
        json_api_url: None,
        biometrics_note: "Biometrics required at embassy or PBGB service office.",
        notes: "Confirm institutional acceptance and accommodation proof requirements on politsei.ee.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // Spain (ES) — .gob.es
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "ES",
        country_name: "Spain",
        visa_type: VisaType::Tourist,
        program_name: "Schengen Short-Stay Visa",
        official_url: "https://www.exteriores.gob.es/en/ServiciosAlCiudadano/Paginas/Consulado-Visados.aspx",
        allowed_suffixes: &[".gob.es"],
        json_api_url: None,
        biometrics_note: "In-person VIS fingerprints and photo required at Spanish consulate or authorised VAC.",
        notes: "Verify local consular jurisdiction on exteriores.gob.es.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "ES",
        country_name: "Spain",
        visa_type: VisaType::DigitalNomad,
        program_name: "International Telework Visa (Digital Nomad Visa)",
        official_url: "https://www.exteriores.gob.es/en/ServiciosAlCiudadano/Paginas/Consulado-Visados.aspx",
        allowed_suffixes: &[".gob.es"],
        json_api_url: None,
        biometrics_note: "Biometrics required at consular visa filing and again for TIE residence card collection in Spain.",
        notes: "Verify current qualification, remote-work tenure, and income thresholds on exteriores.gob.es and inclusion.gob.es.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "ES",
        country_name: "Spain",
        visa_type: VisaType::Startup,
        program_name: "Entrepreneur / Startup Visa",
        official_url: "https://www.inclusion.gob.es/en/web/migraciones",
        allowed_suffixes: &[".gob.es"],
        json_api_url: None,
        biometrics_note: "Biometrics required for visa issuance and TIE residence card.",
        notes: "Verify current business-plan assessment and UGE filing guidance on inclusion.gob.es.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "ES",
        country_name: "Spain",
        visa_type: VisaType::Work,
        program_name: "Employment Residence Visa",
        official_url: "https://www.inclusion.gob.es/en/web/migraciones",
        allowed_suffixes: &[".gob.es"],
        json_api_url: None,
        biometrics_note: "Fingerprints and photo required at consulate and for post-arrival TIE card.",
        notes: "Confirm work authorization requirements with the sponsoring employer and inclusion.gob.es.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "ES",
        country_name: "Spain",
        visa_type: VisaType::Student,
        program_name: "Study Visa",
        official_url: "https://www.exteriores.gob.es/en/ServiciosAlCiudadano/Paginas/Consulado-Visados.aspx",
        allowed_suffixes: &[".gob.es"],
        json_api_url: None,
        biometrics_note: "Consular biometrics required; TIE card biometrics for longer stays.",
        notes: "Verify local Spanish consulate document checklists on exteriores.gob.es.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // Portugal (PT) — .gov.pt
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "PT",
        country_name: "Portugal",
        visa_type: VisaType::Tourist,
        program_name: "Schengen Short-Stay Visa",
        official_url: "https://vistos.mne.gov.pt/en/short-stay-visas-schengen",
        allowed_suffixes: &[".gov.pt"],
        json_api_url: None,
        biometrics_note: "VIS fingerprints and photo required at Portuguese consulate or authorised VAC.",
        notes: "Verify short-stay Schengen requirements on vistos.mne.gov.pt.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "PT",
        country_name: "Portugal",
        visa_type: VisaType::DigitalNomad,
        program_name: "Digital Nomad / Remote Work Visa (D8)",
        official_url: "https://vistos.mne.gov.pt/en/national-visas",
        allowed_suffixes: &[".gov.pt"],
        json_api_url: None,
        biometrics_note: "Biometrics at consulate/VAC and again during AIMA residence permit appointment in Portugal.",
        notes: "Check temporary-stay vs. residence D8 options and current requirements on vistos.mne.gov.pt and eportugal.gov.pt.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "PT",
        country_name: "Portugal",
        visa_type: VisaType::Startup,
        program_name: "Startup Visa / Entrepreneur (D2)",
        official_url: "https://eportugal.gov.pt/en/",
        allowed_suffixes: &[".gov.pt"],
        json_api_url: None,
        biometrics_note: "Biometrics collected at visa filing and during residence permit issuance.",
        notes: "Check incubator certification and current national visa steps on eportugal.gov.pt and portaldascomunidades.mne.gov.pt.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "PT",
        country_name: "Portugal",
        visa_type: VisaType::Work,
        program_name: "National Residence Visa for Work",
        official_url: "https://portaldascomunidades.mne.gov.pt/en/",
        allowed_suffixes: &[".gov.pt"],
        json_api_url: None,
        biometrics_note: "Consular and AIMA residence biometrics apply.",
        notes: "Verify employment contract documentation on portaldascomunidades.mne.gov.pt.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "PT",
        country_name: "Portugal",
        visa_type: VisaType::Student,
        program_name: "National Study Visa",
        official_url: "https://vistos.mne.gov.pt/en/national-visas",
        allowed_suffixes: &[".gov.pt"],
        json_api_url: None,
        biometrics_note: "Consular and post-arrival residence biometrics apply.",
        notes: "Verify admission proof and consular checklists on vistos.mne.gov.pt.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // Germany (DE) — .de
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "DE",
        country_name: "Germany",
        visa_type: VisaType::Tourist,
        program_name: "Schengen Short-Stay Visa",
        official_url: "https://www.auswaertiges-amt.de/en/visa-service",
        allowed_suffixes: &[".de"],
        json_api_url: None,
        biometrics_note: "VIS fingerprints and photo at German embassy/consulate or authorised VAC.",
        notes: "Verify local mission booking procedures on auswaertiges-amt.de.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "DE",
        country_name: "Germany",
        visa_type: VisaType::DigitalNomad,
        program_name: "No Standalone DNV (see Freelance / Freiberufler Permit)",
        official_url: "https://www.auswaertiges-amt.de/en/visa-service",
        allowed_suffixes: &[".de"],
        json_api_url: None,
        biometrics_note: "In-person biometrics required at German mission or local Ausländerbehörde.",
        notes: "Germany has no dedicated digital nomad visa; remote freelancers may evaluate the Freiberufler self-employment permit.",
        has_pathway: false,
    },
    VisaPortalSpec {
        country_iso2: "DE",
        country_name: "Germany",
        visa_type: VisaType::Startup,
        program_name: "Self-Employment / Founder Residence Permit",
        official_url: "https://digital.diplo.de/",
        allowed_suffixes: &[".de"],
        json_api_url: None,
        biometrics_note: "In-person appointment for fingerprints/biometrics at the German mission.",
        notes: "Use the Consular Services Portal (digital.diplo.de) for official national visa intake.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "DE",
        country_name: "Germany",
        visa_type: VisaType::Work,
        program_name: "EU Blue Card / Opportunity Card (Chancenkarte) / Work Visa",
        official_url: "https://digital.diplo.de/",
        allowed_suffixes: &[".de"],
        json_api_url: None,
        biometrics_note: "In-person biometrics required at embassy/consulate and local foreigners' authority.",
        notes: "Check degree recognition and current skilled immigration rules via digital.diplo.de and auswaertiges-amt.de.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "DE",
        country_name: "Germany",
        visa_type: VisaType::Student,
        program_name: "National Visa for Studying",
        official_url: "https://digital.diplo.de/",
        allowed_suffixes: &[".de"],
        json_api_url: None,
        biometrics_note: "In-person appointment for biometrics at German diplomatic mission.",
        notes: "Use digital.diplo.de for official German student visa applications.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // France (FR) — .gouv.fr
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "FR",
        country_name: "France",
        visa_type: VisaType::Tourist,
        program_name: "Schengen Short-Stay Visa",
        official_url: "https://france-visas.gouv.fr/en/web/france-visas/short-stay-visa",
        allowed_suffixes: &[".gouv.fr"],
        json_api_url: None,
        biometrics_note: "VIS fingerprints and photo at consulate or authorised VAC.",
        notes: "Use the official Visa Wizard on france-visas.gouv.fr for nationality-specific rules.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "FR",
        country_name: "France",
        visa_type: VisaType::DigitalNomad,
        program_name: "No Standalone Digital Nomad Visa",
        official_url: "https://france-visas.gouv.fr/en/",
        allowed_suffixes: &[".gouv.fr"],
        json_api_url: None,
        biometrics_note: "Standard consular biometrics apply to alternative long-stay visa routes.",
        notes: "France has no dedicated digital nomad visa; evaluate long-stay visitor or Passeport Talent routes on france-visas.gouv.fr.",
        has_pathway: false,
    },
    VisaPortalSpec {
        country_iso2: "FR",
        country_name: "France",
        visa_type: VisaType::Startup,
        program_name: "Talent Passport (Passeport Talent — Founder / Innovative Project)",
        official_url: "https://france-visas.gouv.fr/en/international-talents-and-economic-attractiveness",
        allowed_suffixes: &[".gouv.fr"],
        json_api_url: None,
        biometrics_note: "Biometrics required at consulate/VAC and prefecture for multi-year residence card.",
        notes: "Verify official Talent Passport eligibility and required project recognition on france-visas.gouv.fr.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "FR",
        country_name: "France",
        visa_type: VisaType::Investor,
        program_name: "Talent Passport (Business Investor)",
        official_url: "https://france-visas.gouv.fr/en/international-talents-and-economic-attractiveness",
        allowed_suffixes: &[".gouv.fr"],
        json_api_url: None,
        biometrics_note: "Biometrics required at consulate/VAC and prefecture.",
        notes: "Confirm current direct investment criteria on france-visas.gouv.fr.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "FR",
        country_name: "France",
        visa_type: VisaType::Work,
        program_name: "Long-Stay Work Visa / Passeport Talent",
        official_url: "https://france-visas.gouv.fr/en/professional-purpose",
        allowed_suffixes: &[".gouv.fr"],
        json_api_url: None,
        biometrics_note: "Biometrics collected at consulate/VAC.",
        notes: "Verify work authorisation steps on france-visas.gouv.fr.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "FR",
        country_name: "France",
        visa_type: VisaType::Student,
        program_name: "Long-Stay Student Visa (VLS-TS)",
        official_url: "https://france-visas.gouv.fr/en/student",
        allowed_suffixes: &[".gouv.fr"],
        json_api_url: None,
        biometrics_note: "Biometrics collected at consulate/VAC.",
        notes: "Verify Études en France steps and document checklists on france-visas.gouv.fr.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "FR",
        country_name: "France",
        visa_type: VisaType::Transit,
        program_name: "Airport Transit Visa (ATV)",
        official_url: "https://france-visas.gouv.fr/en/airport-transit-visa",
        allowed_suffixes: &[".gouv.fr"],
        json_api_url: None,
        biometrics_note: "VIS biometrics apply when an ATV is required.",
        notes: "Check exemptions on france-visas.gouv.fr.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // United Arab Emirates (AE) — .ae / .gov.ae
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "AE",
        country_name: "United Arab Emirates",
        visa_type: VisaType::Tourist,
        program_name: "UAE Tourist Visa",
        official_url: "https://u.ae/en/information-and-services/visa-and-emirates-id/visit-visas",
        allowed_suffixes: &[".ae", ".gov.ae"],
        json_api_url: None,
        biometrics_note: "Biometrics/e-gate checks may occur at entry; Emirates ID biometrics apply only to residence visas.",
        notes: "Verify visa-on-arrival or pre-arranged tourist visa rules on u.ae and icp.gov.ae.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AE",
        country_name: "United Arab Emirates",
        visa_type: VisaType::Business,
        program_name: "Business Visit Visa",
        official_url: "https://u.ae/en/information-and-services/visa-and-emirates-id/visit-visas",
        allowed_suffixes: &[".ae", ".gov.ae"],
        json_api_url: None,
        biometrics_note: "Entry verification on arrival; Emirates ID biometrics only for residence permits.",
        notes: "Check current business exploration visit visa requirements on u.ae.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AE",
        country_name: "United Arab Emirates",
        visa_type: VisaType::DigitalNomad,
        program_name: "Virtual Work Residence Visa",
        official_url: "https://u.ae/en/information-and-services/visa-and-emirates-id/residence-visas/residence-visa-for-working-outside-the-uae",
        allowed_suffixes: &[".ae", ".gov.ae"],
        json_api_url: None,
        biometrics_note: "In-country medical fitness test and Emirates ID biometrics required after entry.",
        notes: "Verify current proof of remote employment/ownership and health insurance rules on u.ae and icp.gov.ae.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AE",
        country_name: "United Arab Emirates",
        visa_type: VisaType::Startup,
        program_name: "Golden Visa (Entrepreneurs)",
        official_url: "https://u.ae/en/information-and-services/visa-and-emirates-id/residence-visas/golden-visa",
        allowed_suffixes: &[".ae", ".gov.ae"],
        json_api_url: None,
        biometrics_note: "In-country medical check and Emirates ID biometrics required.",
        notes: "Verify current nomination and project-approval rules on u.ae and icp.gov.ae.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AE",
        country_name: "United Arab Emirates",
        visa_type: VisaType::Investor,
        program_name: "Golden Visa (Investors)",
        official_url: "https://icp.gov.ae/en/",
        allowed_suffixes: &[".ae", ".gov.ae"],
        json_api_url: None,
        biometrics_note: "In-country medical check and Emirates ID biometrics required.",
        notes: "Verify current real-estate or public investment criteria on icp.gov.ae and u.ae.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AE",
        country_name: "United Arab Emirates",
        visa_type: VisaType::Work,
        program_name: "Employment Residence Visa",
        official_url: "https://u.ae/en/information-and-services/visa-and-emirates-id/residence-visas",
        allowed_suffixes: &[".ae", ".gov.ae"],
        json_api_url: None,
        biometrics_note: "In-country medical fitness exam and Emirates ID biometrics required.",
        notes: "Verify sponsorship rules on u.ae and icp.gov.ae.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AE",
        country_name: "United Arab Emirates",
        visa_type: VisaType::Student,
        program_name: "Student Residence Visa",
        official_url: "https://u.ae/en/information-and-services/visa-and-emirates-id/residence-visas/residence-visa-for-studying-in-the-uae",
        allowed_suffixes: &[".ae", ".gov.ae"],
        json_api_url: None,
        biometrics_note: "In-country medical check and Emirates ID biometrics required.",
        notes: "Requires university/institution sponsorship; confirm current requirements on u.ae.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "AE",
        country_name: "United Arab Emirates",
        visa_type: VisaType::Transit,
        program_name: "UAE Transit Visa",
        official_url: "https://u.ae/en/information-and-services/visa-and-emirates-id/visit-visas/transit-visa",
        allowed_suffixes: &[".ae", ".gov.ae"],
        json_api_url: None,
        biometrics_note: "Standard entry border screening applies.",
        notes: "Typically arranged via UAE-based airlines for qualifying layovers.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // Malaysia (MY) — .my / .gov.my
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "MY",
        country_name: "Malaysia",
        visa_type: VisaType::Tourist,
        program_name: "Social Visit Pass / Malaysia Digital Arrival Card",
        official_url: "https://www.imi.gov.my/index.php/en/main-services/visa/",
        allowed_suffixes: &[".gov.my", ".my"],
        json_api_url: None,
        biometrics_note: "Fingerprints and photo captured at immigration entry checkpoint.",
        notes: "Verify visa exemption and MDAC arrival card requirements on imi.gov.my.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "MY",
        country_name: "Malaysia",
        visa_type: VisaType::DigitalNomad,
        program_name: "DE Rantau Nomad Pass",
        official_url: "https://mdec.my/derantau",
        allowed_suffixes: &[".my", ".gov.my"],
        json_api_url: None,
        biometrics_note: "Pass endorsement and verification completed per MDEC / Immigration Department instructions.",
        notes: "Verify eligible remote-work professions and current documentary requirements directly on mdec.my/derantau.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "MY",
        country_name: "Malaysia",
        visa_type: VisaType::Startup,
        program_name: "Malaysia Tech Entrepreneur Programme (MTEP)",
        official_url: "https://mdec.my/mtep",
        allowed_suffixes: &[".my", ".gov.my"],
        json_api_url: None,
        biometrics_note: "Immigration pass endorsement biometrics apply on approval.",
        notes: "Confirm current new vs. experienced entrepreneur tracks on mdec.my.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "MY",
        country_name: "Malaysia",
        visa_type: VisaType::Work,
        program_name: "Employment Pass",
        official_url: "https://www.imi.gov.my/index.php/en/main-services/pass/visitor-pass/",
        allowed_suffixes: &[".gov.my", ".my"],
        json_api_url: None,
        biometrics_note: "Endorsement and border biometrics apply.",
        notes: "Employer-sponsored work pass; check current guidelines on imi.gov.my.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "MY",
        country_name: "Malaysia",
        visa_type: VisaType::Student,
        program_name: "Student Pass",
        official_url: "https://www.imi.gov.my/index.php/en/main-services/pass/student-pass/",
        allowed_suffixes: &[".gov.my", ".my"],
        json_api_url: None,
        biometrics_note: "Border biometrics and medical screening apply as directed.",
        notes: "Check institutional sponsorship and student pass procedures on imi.gov.my.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // Japan (JP) — .go.jp
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "JP",
        country_name: "Japan",
        visa_type: VisaType::Tourist,
        program_name: "Temporary Visitor Visa (Tourism)",
        official_url: "https://www.mofa.go.jp/j_info/visit/visa/index.html",
        allowed_suffixes: &[".go.jp"],
        json_api_url: None,
        biometrics_note: "Fingerprints and photo taken at Japanese immigration upon arrival.",
        notes: "Check visa-exemption status or eVISA availability on mofa.go.jp.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "JP",
        country_name: "Japan",
        visa_type: VisaType::Business,
        program_name: "Temporary Visitor (Short-Term Business)",
        official_url: "https://www.mofa.go.jp/j_info/visit/visa/index.html",
        allowed_suffixes: &[".go.jp"],
        json_api_url: None,
        biometrics_note: "Arrival biometrics at immigration inspection.",
        notes: "Covers meetings, conferences, and business liaison; excludes remunerated employment in Japan.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "JP",
        country_name: "Japan",
        visa_type: VisaType::DigitalNomad,
        program_name: "Designated Activities (Digital Nomad)",
        official_url: "https://www.mofa.go.jp/ca/fna/pagewe_000001_00046.html",
        allowed_suffixes: &[".go.jp"],
        json_api_url: None,
        biometrics_note: "Arrival biometrics at immigration inspection; confirm private medical insurance proof before travel.",
        notes: "Check eligible nationalities, remote-work rules, and current criteria on mofa.go.jp and moj.go.jp/isa.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "JP",
        country_name: "Japan",
        visa_type: VisaType::Startup,
        program_name: "Business Manager / Startup Visa",
        official_url: "https://www.moj.go.jp/isa/applications/status/businessmanager.html",
        allowed_suffixes: &[".go.jp"],
        json_api_url: None,
        biometrics_note: "Arrival biometrics and Residence Card issuance.",
        notes: "Verify Certificate of Eligibility (CoE) and municipal startup endorsement rules on moj.go.jp/isa.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "JP",
        country_name: "Japan",
        visa_type: VisaType::Work,
        program_name: "Work Status of Residence (CoE Required)",
        official_url: "https://www.moj.go.jp/isa/index.html",
        allowed_suffixes: &[".go.jp"],
        json_api_url: None,
        biometrics_note: "Arrival biometrics and Residence Card issuance.",
        notes: "Most work categories require a Certificate of Eligibility (CoE) prior to visa filing at a Japanese embassy/consulate.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "JP",
        country_name: "Japan",
        visa_type: VisaType::Student,
        program_name: "Student Status of Residence & Visa",
        official_url: "https://www.mofa.go.jp/j_info/visit/visa/",
        allowed_suffixes: &[".go.jp"],
        json_api_url: None,
        biometrics_note: "Arrival biometrics and Residence Card issuance.",
        notes: "Verify CoE and student visa steps with MOFA and Immigration Services Agency (ISA).",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "JP",
        country_name: "Japan",
        visa_type: VisaType::Transit,
        program_name: "Transit Visa",
        official_url: "https://www.mofa.go.jp/j_info/visit/visa/index.html",
        allowed_suffixes: &[".go.jp"],
        json_api_url: None,
        biometrics_note: "Arrival biometrics if clearing Japanese immigration.",
        notes: "Confirm whether a transit visa is required when leaving the airside transit area.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // Singapore (SG) — .gov.sg
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "SG",
        country_name: "Singapore",
        visa_type: VisaType::Tourist,
        program_name: "Visit Pass & SG Arrival Card",
        official_url: "https://www.ica.gov.sg/enter-transit-depart/entering-singapore/visa_requirements",
        allowed_suffixes: &[".gov.sg"],
        json_api_url: None,
        biometrics_note: "Automated iris/fingerprint/facial biometrics collected at ICA checkpoints.",
        notes: "Submit the SG Arrival Card before entry and check visa-required nationality lists on ica.gov.sg.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "SG",
        country_name: "Singapore",
        visa_type: VisaType::Business,
        program_name: "Business Visit Pass",
        official_url: "https://www.ica.gov.sg/enter-transit-depart/entering-singapore/visa_requirements",
        allowed_suffixes: &[".gov.sg"],
        json_api_url: None,
        biometrics_note: "Automated biometrics at ICA arrival checkpoints.",
        notes: "Check whether an entry visa is required for business meetings and conferences on ica.gov.sg.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "SG",
        country_name: "Singapore",
        visa_type: VisaType::DigitalNomad,
        program_name: "No Standalone Digital Nomad Visa",
        official_url: "https://www.mom.gov.sg/passes-and-permits",
        allowed_suffixes: &[".gov.sg"],
        json_api_url: None,
        biometrics_note: "Pass holders register fingerprints and photo with MOM/ICA upon issuance.",
        notes: "Singapore has no dedicated digital nomad visa; evaluate ONE Pass, Tech.Pass, or Employment Pass on mom.gov.sg.",
        has_pathway: false,
    },
    VisaPortalSpec {
        country_iso2: "SG",
        country_name: "Singapore",
        visa_type: VisaType::Startup,
        program_name: "EntrePass",
        official_url: "https://www.mom.gov.sg/passes-and-permits/entrepass",
        allowed_suffixes: &[".gov.sg"],
        json_api_url: None,
        biometrics_note: "Fingerprints and photo registered with MOM after in-principle approval.",
        notes: "For eligible foreign entrepreneurs establishing venture-backed or innovative businesses in Singapore.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "SG",
        country_name: "Singapore",
        visa_type: VisaType::Investor,
        program_name: "Overseas Networks & Expertise (ONE) Pass / Investor Pathways",
        official_url: "https://www.mom.gov.sg/passes-and-permits/overseas-networks-and-expertise-pass",
        allowed_suffixes: &[".gov.sg"],
        json_api_url: None,
        biometrics_note: "Fingerprints and photo registered during pass issuance.",
        notes: "Verify current eligibility criteria directly on mom.gov.sg.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "SG",
        country_name: "Singapore",
        visa_type: VisaType::Work,
        program_name: "Employment Pass / Tech.Pass / ONE Pass",
        official_url: "https://www.mom.gov.sg/passes-and-permits",
        allowed_suffixes: &[".gov.sg"],
        json_api_url: None,
        biometrics_note: "Biometrics registered with MOM after in-principle approval.",
        notes: "Check COMPASS framework and current pass criteria directly on mom.gov.sg.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "SG",
        country_name: "Singapore",
        visa_type: VisaType::Student,
        program_name: "Student's Pass (STP)",
        official_url: "https://www.ica.gov.sg/reside/STP/apply",
        allowed_suffixes: &[".gov.sg"],
        json_api_url: None,
        biometrics_note: "Fingerprints and photo registered at ICA during STP completion of formalities.",
        notes: "Apply via official SOLAR system linked from ica.gov.sg.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "SG",
        country_name: "Singapore",
        visa_type: VisaType::Transit,
        program_name: "Transit / Visa Free Transit Facility (VFTF)",
        official_url: "https://www.ica.gov.sg/enter-transit-depart/entering-singapore/visa-free-transit-facility",
        allowed_suffixes: &[".gov.sg"],
        json_api_url: None,
        biometrics_note: "Automated checkpoint biometrics apply if clearing immigration.",
        notes: "Confirm VFTF eligibility criteria directly on ica.gov.sg.",
        has_pathway: true,
    },
    // -------------------------------------------------------------------------
    // India (IN) — .gov.in
    // -------------------------------------------------------------------------
    VisaPortalSpec {
        country_iso2: "IN",
        country_name: "India",
        visa_type: VisaType::Tourist,
        program_name: "e-Tourist / Tourist Visa",
        official_url: "https://indianvisaonline.gov.in/",
        allowed_suffixes: &[".gov.in"],
        json_api_url: None,
        biometrics_note: "Biometrics captured at Indian immigration counter upon arrival (or at VAC for sticker visas).",
        notes: "Use ONLY indianvisaonline.gov.in (.gov.in); beware lookalike third-party .com/.org sites.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "IN",
        country_name: "India",
        visa_type: VisaType::Business,
        program_name: "Business Visa (B / e-Business)",
        official_url: "https://indianvisaonline.gov.in/",
        allowed_suffixes: &[".gov.in"],
        json_api_url: None,
        biometrics_note: "Arrival biometrics for e-Visa; VAC/mission biometrics for regular sticker visas.",
        notes: "Verify permitted business activities and current requirements on indianvisaonline.gov.in and mha.gov.in.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "IN",
        country_name: "India",
        visa_type: VisaType::DigitalNomad,
        program_name: "No Standalone Digital Nomad Visa",
        official_url: "https://www.mha.gov.in/en/divisionofmha/foreigners-division",
        allowed_suffixes: &[".gov.in"],
        json_api_url: None,
        biometrics_note: "Biometrics follow the actual visa category (e-Tourist / Business / Employment) obtained.",
        notes: "India does not currently offer a standalone digital nomad visa; confirm permitted activities on mha.gov.in.",
        has_pathway: false,
    },
    VisaPortalSpec {
        country_iso2: "IN",
        country_name: "India",
        visa_type: VisaType::Work,
        program_name: "Employment Visa (E)",
        official_url: "https://www.mha.gov.in/en/divisionofmha/foreigners-division",
        allowed_suffixes: &[".gov.in"],
        json_api_url: None,
        biometrics_note: "Biometrics required at mission/VAC; post-arrival FRRO registration may apply.",
        notes: "Verify sponsorship and FRRO registration rules on mha.gov.in and indianvisaonline.gov.in.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "IN",
        country_name: "India",
        visa_type: VisaType::Student,
        program_name: "Student Visa & FRRO Registration",
        official_url: "https://indianvisaonline.gov.in/",
        allowed_suffixes: &[".gov.in"],
        json_api_url: None,
        biometrics_note: "Biometrics at mission/VAC; post-arrival FRRO registration via indianfrro.gov.in.",
        notes: "Use official .gov.in portals only; never pay third-party lookalike visa websites.",
        has_pathway: true,
    },
    VisaPortalSpec {
        country_iso2: "IN",
        country_name: "India",
        visa_type: VisaType::Transit,
        program_name: "Transit Visa",
        official_url: "https://indianvisaonline.gov.in/",
        allowed_suffixes: &[".gov.in"],
        json_api_url: None,
        biometrics_note: "Biometrics required if clearing immigration with a transit visa.",
        notes: "Verify transit requirements on indianvisaonline.gov.in.",
        has_pathway: true,
    },
];

/// Validates that `url` is an HTTPS official government URL whose host matches
/// one of `allowed_suffixes` strictly on a dot boundary.
///
/// Rejects:
/// - non-HTTPS schemes (`http://`, `ftp://`, `javascript:`, etc.),
/// - userinfo spoofing (`https://gov.uk@evil.com/`),
/// - backslashes, control characters, IP literals, and non-443 ports,
/// - lookalike third-party domains (e.g. `indianvisaonline.com`, `uk-gov-visa.org`, `fakegov.uk`).
#[must_use]
pub fn is_official_gov_url(url: &str, allowed_suffixes: &[&str]) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || allowed_suffixes.is_empty() {
        return false;
    }
    if trimmed.chars().any(|c| c.is_control() || c == '\\') {
        return false;
    }
    let Ok(parsed) = Url::parse(trimmed) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    if let Some(port) = parsed.port()
        && port != 443
    {
        return false;
    }
    let Some(Host::Domain(raw_host)) = parsed.host() else {
        return false;
    };
    let host = raw_host.to_ascii_lowercase();
    if host.is_empty() || host.ends_with('.') || host.contains("..") {
        return false;
    }

    allowed_suffixes.iter().any(|raw_suffix| {
        let suffix = raw_suffix
            .trim()
            .trim_start_matches('.')
            .to_ascii_lowercase();
        if suffix.is_empty() || suffix.ends_with('.') || suffix.contains("..") {
            return false;
        }
        host == suffix || host.ends_with(&format!(".{suffix}"))
    })
}

/// Lists all built-in official government visa portal records across 15+ jurisdictions.
#[must_use]
pub fn list_visa_portals() -> Vec<VisaPortalRecord> {
    VISA_PORTALS.iter().map(VisaPortalRecord::from).collect()
}

/// Additional official government immigration/visa portal tuples `(iso2, url, allowed_suffixes)`
/// used to validate anti-spoofing coverage across extra jurisdictions beyond the core 15.
pub const ADDITIONAL_OFFICIAL_GOV_PORTALS: &[(&str, &str, &[&str])] = &[
    ("NZ", "https://www.immigration.govt.nz/", &[".govt.nz"]),
    (
        "IE",
        "https://www.irishimmigration.ie/",
        &[".irishimmigration.ie", ".gov.ie"],
    ),
    (
        "CH",
        "https://www.sem.admin.ch/sem/en/home.html",
        &[".admin.ch"],
    ),
    ("NL", "https://ind.nl/en", &["ind.nl", ".overheid.nl"]),
    (
        "SE",
        "https://www.migrationsverket.se/English.html",
        &[".migrationsverket.se"],
    ),
    ("NO", "https://www.udi.no/en/", &[".udi.no"]),
    ("DK", "https://www.nyidanmark.dk/en-GB", &[".nyidanmark.dk"]),
    ("KR", "https://www.visa.go.kr/", &[".go.kr"]),
    ("BR", "https://www.gov.br/mre/pt-br", &[".gov.br"]),
    ("ZA", "https://www.dha.gov.za/", &[".gov.za"]),
    ("TW", "https://www.boca.gov.tw/", &[".gov.tw"]),
    ("ID", "https://www.imigrasi.go.id/", &[".go.id"]),
];

/// Returns `true` when every URL in [`ADDITIONAL_OFFICIAL_GOV_PORTALS`] passes
/// [`is_official_gov_url`] against its configured allowlisted suffixes.
#[must_use]
pub fn verify_additional_official_gov_portals() -> bool {
    ADDITIONAL_OFFICIAL_GOV_PORTALS
        .iter()
        .all(|(_iso2, url, suffixes)| is_official_gov_url(url, suffixes))
}

/// Normalizes a country name, ISO-2 code, or common alias to our canonical ISO-2 code.
#[must_use]
fn normalize_country_code(country_or_code: &str) -> String {
    let q = country_or_code.trim().to_ascii_lowercase();
    match q.as_str() {
        "us" | "usa" | "united states" | "united states of america" | "america" => "US".to_string(),
        "uk" | "gb" | "gbr" | "britain" | "great britain" | "united kingdom" | "england" => {
            "GB".to_string()
        }
        "ca" | "can" | "canada" => "CA".to_string(),
        "au" | "aus" | "australia" => "AU".to_string(),
        "eu" | "eea" | "schengen" | "europe" | "european union" => "EU".to_string(),
        "ee" | "est" | "estonia" => "EE".to_string(),
        "es" | "esp" | "spain" => "ES".to_string(),
        "pt" | "prt" | "portugal" => "PT".to_string(),
        "de" | "deu" | "germany" => "DE".to_string(),
        "fr" | "fra" | "france" => "FR".to_string(),
        "ae" | "uae" | "are" | "united arab emirates" | "dubai" | "abu dhabi" => "AE".to_string(),
        "my" | "mys" | "malaysia" => "MY".to_string(),
        "jp" | "jpn" | "japan" => "JP".to_string(),
        "sg" | "sgp" | "singapore" => "SG".to_string(),
        "in" | "ind" | "india" => "IN".to_string(),
        other => other.to_ascii_uppercase(),
    }
}

/// Looks up official government visa portal records by country (ISO-2, name, or alias)
/// and optional [`VisaType`] filter.
#[must_use]
pub fn lookup_visas(country_or_code: &str, visa_type: Option<VisaType>) -> Vec<VisaPortalRecord> {
    let trimmed = country_or_code.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let iso2 = normalize_country_code(trimmed);
    let q_lower = trimmed.to_ascii_lowercase();

    VISA_PORTALS
        .iter()
        .filter(|spec| {
            let country_match = spec.country_iso2.eq_ignore_ascii_case(&iso2)
                || spec.country_name.to_ascii_lowercase() == q_lower
                || (q_lower.len() >= 4
                    && spec.country_name.to_ascii_lowercase().contains(&q_lower));
            let type_match = visa_type.is_none_or(|vt| spec.visa_type == vt);
            country_match && type_match
        })
        .map(VisaPortalRecord::from)
        .collect()
}

/// Parses a zero-key GOV.UK Content API JSON payload (`https://www.gov.uk/api/content/<slug>`).
#[must_use]
pub fn parse_gov_uk_visa_json(
    json: &Value,
    official_url: &str,
    last_checked: &str,
) -> VisaLiveSummary {
    let title = json
        .get("title")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let description = json
        .get("description")
        .and_then(Value::as_str)
        .map(|s| truncate_chars(&strip_html_tags(s), 280))
        .filter(|s| !s.is_empty());
    let updated_at = json
        .get("public_updated_at")
        .or_else(|| json.get("updated_at"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let organisations = json
        .get("links")
        .and_then(|l| l.get("organisations"))
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|org| org.get("title").and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();

    VisaLiveSummary {
        official_url: official_url.to_string(),
        status: "ok".to_string(),
        title,
        description,
        updated_at,
        organisations,
        last_checked: last_checked.to_string(),
    }
}

/// Fetches a live JSON summary for a [`VisaPortalRecord`] when an official zero-key
/// API endpoint is configured and passes [`is_official_gov_url`].
///
/// Stops cleanly on CAPTCHA/WAF blocks or non-2xx responses.
pub async fn fetch_visa_summary(
    fetcher: &dyn Fetcher,
    record: &VisaPortalRecord,
    last_checked: &str,
) -> SocialResult<VisaLiveSummary> {
    let Some(ref api_url) = record.json_api_url else {
        return Ok(VisaLiveSummary {
            official_url: record.official_url.clone(),
            status: "unsupported".to_string(),
            title: None,
            description: None,
            updated_at: None,
            organisations: Vec::new(),
            last_checked: last_checked.to_string(),
        });
    };

    let suffix_refs: Vec<&str> = record.allowed_suffixes.iter().map(String::as_str).collect();
    if !is_official_gov_url(api_url, &suffix_refs) {
        return Err(SocialError::InvalidInput(format!(
            "refusing to fetch non-official visa API URL: {api_url}"
        )));
    }

    let resp = match fetcher.fetch(api_get(api_url.clone())).await {
        Ok(r) => r,
        Err(_) => {
            return Ok(VisaLiveSummary {
                official_url: record.official_url.clone(),
                status: "unavailable".to_string(),
                title: None,
                description: None,
                updated_at: None,
                organisations: Vec::new(),
                last_checked: last_checked.to_string(),
            });
        }
    };

    let lower = String::from_utf8_lossy(&resp.body).to_ascii_lowercase();
    if is_captcha_or_waf(resp.status, &lower) {
        return Ok(VisaLiveSummary {
            official_url: record.official_url.clone(),
            status: "captcha_blocked".to_string(),
            title: None,
            description: None,
            updated_at: None,
            organisations: Vec::new(),
            last_checked: last_checked.to_string(),
        });
    }

    if resp.status >= 400 {
        return Ok(VisaLiveSummary {
            official_url: record.official_url.clone(),
            status: "unavailable".to_string(),
            title: None,
            description: None,
            updated_at: None,
            organisations: Vec::new(),
            last_checked: last_checked.to_string(),
        });
    }

    let json: Value = serde_json::from_slice(&resp.body).map_err(|e| SocialError::Parse {
        source_name: "gov_uk_visa_api".to_string(),
        detail: e.to_string(),
    })?;

    Ok(parse_gov_uk_visa_json(
        &json,
        &record.official_url,
        last_checked,
    ))
}

/// Queries official government visa portals for a country (and optional [`VisaType`]),
/// optionally fetching live zero-key JSON summaries where published (e.g. GOV.UK).
pub async fn search_visas(
    fetcher: Option<Arc<dyn Fetcher>>,
    query: VisaLookupQuery,
) -> SocialResult<VisaReport> {
    let trimmed = query.country.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }

    let portals = lookup_visas(trimmed, query.visa_type);
    if portals.is_empty() {
        return Err(SocialError::InvalidInput(format!(
            "no official visa portal found for '{trimmed}' (supported ISO-2: US, GB, CA, AU, EU, EE, ES, PT, DE, FR, AE, MY, JP, SG, IN)"
        )));
    }

    let country_iso2 = portals[0].country_iso2.clone();
    let country_name = portals[0].country_name.clone();
    let mut visa_types = Vec::new();
    for p in &portals {
        if !visa_types.contains(&p.visa_type) {
            visa_types.push(p.visa_type);
        }
    }

    let last_checked = current_unix_date_string();
    let mut live_summaries = Vec::new();
    let mut warnings = Vec::new();
    let mut live_status = None;

    if query.fetch_live {
        let mut seen_apis = HashSet::new();
        for portal in &portals {
            let Some(ref api_url) = portal.json_api_url else {
                continue;
            };
            if !seen_apis.insert(api_url.clone()) {
                continue;
            }
            match fetcher {
                Some(ref f) => match fetch_visa_summary(&**f, portal, &last_checked).await {
                    Ok(summary) => {
                        if summary.status == "captcha_blocked" {
                            warnings.push(PlatformDiagnostic::AuthRequired {
                                platform: format!("visa:{}", portal.country_iso2),
                                hint: format!(
                                    "Official portal gated by CAPTCHA/WAF; open directly: {}",
                                    portal.official_url
                                ),
                            });
                        } else if summary.status == "unavailable" {
                            warnings.push(PlatformDiagnostic::SourceError {
                                platform: format!("visa:{}", portal.country_iso2),
                                detail: format!("Live JSON summary unavailable for {api_url}"),
                            });
                        }
                        live_summaries.push(summary);
                    }
                    Err(err) => {
                        warnings.push(PlatformDiagnostic::SourceError {
                            platform: format!("visa:{}", portal.country_iso2),
                            detail: err.to_string(),
                        });
                    }
                },
                None => {
                    live_summaries.push(VisaLiveSummary {
                        official_url: portal.official_url.clone(),
                        status: "skipped".to_string(),
                        title: None,
                        description: None,
                        updated_at: None,
                        organisations: Vec::new(),
                        last_checked: last_checked.clone(),
                    });
                }
            }
        }

        live_status = Some(if live_summaries.is_empty() {
            "unsupported".to_string()
        } else if live_summaries.iter().all(|s| s.status == "ok") {
            "ok".to_string()
        } else if live_summaries.iter().any(|s| s.status == "ok") {
            "partial".to_string()
        } else if live_summaries.iter().any(|s| s.status == "captcha_blocked") {
            "captcha_blocked".to_string()
        } else if live_summaries.iter().all(|s| s.status == "skipped") {
            "skipped".to_string()
        } else {
            "unavailable".to_string()
        });
    }

    Ok(VisaReport {
        country_iso2,
        country_name,
        visa_types,
        portals,
        live_status,
        live_summaries,
        warnings,
        last_checked,
        disclaimer: VISA_DISCLAIMER.to_string(),
    })
}

fn is_captcha_or_waf(status: u16, lower_body: &str) -> bool {
    const MARKERS: &[&str] = &[
        "captcha",
        "recaptcha",
        "hcaptcha",
        "cf-chl",
        "turnstile",
        "verify you are human",
        "attention required! | cloudflare",
        "access denied",
    ];
    let _ = status;
    MARKERS.iter().any(|m| lower_body.contains(m))
}

fn current_unix_date_string() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // Days since 1970-01-01 using Howard Hinnant's civil_from_days algorithm (no chrono dep).
    let z = (secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[test]
    fn all_registry_portals_pass_anti_spoofing_guard_and_cover_15_jurisdictions() {
        let portals = list_visa_portals();
        assert!(portals.len() >= 80, "expected rich multi-pathway registry");

        let required_iso2 = [
            "US", "GB", "CA", "AU", "EU", "EE", "ES", "PT", "DE", "FR", "AE", "MY", "JP", "SG",
            "IN",
        ];
        for code in required_iso2 {
            let matches = lookup_visas(code, None);
            assert!(!matches.is_empty(), "missing jurisdiction {code}");
        }

        for p in &portals {
            let suffixes: Vec<&str> = p.allowed_suffixes.iter().map(String::as_str).collect();
            assert!(
                is_official_gov_url(&p.official_url, &suffixes),
                "official_url failed guard for {} ({:?}): {}",
                p.country_iso2,
                p.visa_type,
                p.official_url
            );
            if let Some(ref api_url) = p.json_api_url {
                assert!(
                    is_official_gov_url(api_url, &suffixes),
                    "json_api_url failed guard for {} ({:?}): {}",
                    p.country_iso2,
                    p.visa_type,
                    api_url
                );
            }
            assert!(!p.program_name.is_empty());
            assert!(!p.biometrics_note.is_empty());
            assert!(!p.notes.is_empty());
        }
    }

    #[test]
    fn anti_spoofing_guard_rejects_lookalikes_http_userinfo_and_ip_literals() {
        assert!(is_official_gov_url(
            "https://indianvisaonline.gov.in/",
            &[".gov.in"]
        ));
        assert!(is_official_gov_url(
            "https://www.gov.uk/api/content/student-visa",
            &[".gov.uk"]
        ));
        assert!(is_official_gov_url(
            "https://gov.uk/standard-visitor",
            &[".gov.uk"]
        ));
        assert!(is_official_gov_url(
            "https://immi.homeaffairs.gov.au/visas",
            &[".gov.au"]
        ));
        assert!(is_official_gov_url("https://travel.state.gov/", &[".gov"]));

        // Lookalike third-party domains
        assert!(!is_official_gov_url(
            "https://indianvisaonline.com/",
            &[".gov.in"]
        ));
        assert!(!is_official_gov_url(
            "https://uk-gov-visa.org/student-visa",
            &[".gov.uk"]
        ));
        assert!(!is_official_gov_url("https://fakegov.uk/", &[".gov.uk"]));
        assert!(!is_official_gov_url(
            "https://www.gov.uk.evil.com/student-visa",
            &[".gov.uk"]
        ));
        // Non-HTTPS
        assert!(!is_official_gov_url(
            "http://www.gov.uk/student-visa",
            &[".gov.uk"]
        ));
        assert!(!is_official_gov_url("ftp://gov.uk/file", &[".gov.uk"]));
        // Userinfo `@` trick
        assert!(!is_official_gov_url(
            "https://www.gov.uk@evil.com/student-visa",
            &[".gov.uk"]
        ));
        assert!(!is_official_gov_url(
            "https://user:pass@www.gov.uk/student-visa",
            &[".gov.uk"]
        ));
        // Non-443 port & IP literal & empty suffixes
        assert!(!is_official_gov_url(
            "https://www.gov.uk:8443/student-visa",
            &[".gov.uk"]
        ));
        assert!(!is_official_gov_url("https://127.0.0.1/", &[".gov.uk"]));
        assert!(!is_official_gov_url("https://www.gov.uk/", &[]));
    }

    #[test]
    fn visa_type_parsing_handles_aliases_and_roundtrips_serde() {
        assert_eq!(
            VisaType::parse("digital-nomad"),
            Some(VisaType::DigitalNomad)
        );
        assert_eq!(VisaType::parse("DNV"), Some(VisaType::DigitalNomad));
        assert_eq!(VisaType::parse("telework"), Some(VisaType::DigitalNomad));
        assert_eq!(VisaType::parse("student"), Some(VisaType::Student));
        assert_eq!(VisaType::parse("visitor"), Some(VisaType::Tourist));
        assert_eq!(VisaType::parse("unknown-xyz"), None);

        let rec = lookup_visas("UK", Some(VisaType::Startup))
            .into_iter()
            .next();
        assert!(rec.is_some());
        let json = serde_json::to_string(&rec).expect("serialize");
        let back: Option<VisaPortalRecord> = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(rec, back);
    }

    #[test]
    fn honest_no_pathway_flags_for_countries_without_standalone_dnv() {
        for code in ["US", "GB", "AU", "EU", "DE", "FR", "SG", "IN"] {
            let dnv = lookup_visas(code, Some(VisaType::DigitalNomad));
            assert_eq!(dnv.len(), 1, "expected 1 DNV entry for {code}");
            assert!(
                !dnv[0].has_pathway,
                "expected has_pathway=false for {code} DNV"
            );
        }
        for code in ["EE", "ES", "PT", "AE", "MY", "JP", "CA"] {
            let dnv = lookup_visas(code, Some(VisaType::DigitalNomad));
            assert_eq!(dnv.len(), 1, "expected 1 DNV entry for {code}");
            assert!(
                dnv[0].has_pathway,
                "expected has_pathway=true for {code} DNV"
            );
        }
    }

    #[test]
    fn canada_suv_notes_intake_status_and_no_hardcoded_stale_fees() {
        let ca_suv = lookup_visas("Canada", Some(VisaType::Startup));
        assert_eq!(ca_suv.len(), 1);
        assert!(
            ca_suv[0]
                .notes
                .to_ascii_lowercase()
                .contains("intake status")
        );

        // Guard against accidental hardcoded currency fee amounts in static notes/program names.
        for p in list_visa_portals() {
            let hay = format!("{} {} {}", p.program_name, p.biometrics_note, p.notes);
            assert!(
                !hay.contains('$') && !hay.contains('£') && !hay.contains('€'),
                "unexpected currency symbol in static visa entry for {} {:?}",
                p.country_iso2,
                p.visa_type
            );
        }
    }

    #[test]
    fn parses_gov_uk_content_api_json_with_organisations() {
        let payload = serde_json::json!({
            "title": "Innovator Founder visa",
            "description": "<p>Set up and run an innovative business in the UK.</p>",
            "public_updated_at": "2026-04-01T09:30:00Z",
            "links": {
                "organisations": [
                    { "title": "Home Office" },
                    { "title": "UK Visas and Immigration" }
                ]
            }
        });
        let summary = parse_gov_uk_visa_json(
            &payload,
            "https://www.gov.uk/innovator-founder-visa",
            "2026-12-22",
        );
        assert_eq!(summary.status, "ok");
        assert_eq!(summary.title.as_deref(), Some("Innovator Founder visa"));
        assert_eq!(
            summary.description.as_deref(),
            Some("Set up and run an innovative business in the UK.")
        );
        assert_eq!(summary.updated_at.as_deref(), Some("2026-04-01T09:30:00Z"));
        assert_eq!(
            summary.organisations,
            vec!["Home Office", "UK Visas and Immigration"]
        );
    }

    #[tokio::test]
    async fn search_visas_fetches_gov_uk_live_json_and_dedups_shared_endpoints() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json(
                    "www.gov.uk/api/content/standard-visitor",
                    r#"{"title":"Standard Visitor","description":"Visit the UK for tourism or business.","public_updated_at":"2026-05-10T12:00:00Z","links":{"organisations":[{"title":"UK Visas and Immigration"}]}}"#,
                )
                .with_json(
                    "www.gov.uk/api/content/student-visa",
                    r#"{"title":"Student visa","description":"Apply for a Student visa.","public_updated_at":"2026-06-01T08:00:00Z"}"#,
                )
                .with_json(
                    "www.gov.uk/api/content/innovator-founder-visa",
                    r#"{"title":"Innovator Founder visa","description":"Start an innovative business.","public_updated_at":"2026-04-01T09:30:00Z"}"#,
                )
                .with_json(
                    "www.gov.uk/api/content/skilled-worker-visa",
                    r#"{"title":"Skilled Worker visa","description":"Come to the UK to do an eligible job.","public_updated_at":"2026-07-01T08:00:00Z"}"#,
                )
                .with_json(
                    "www.gov.uk/api/content/tier-1-investor",
                    r#"{"title":"Investor visa (Tier 1)","description":"Closed to new applicants.","public_updated_at":"2022-02-17T10:00:00Z"}"#,
                )
                .with_json(
                    "www.gov.uk/api/content/transit-visa",
                    r#"{"title":"Visa to pass through the UK in transit","description":"Check if you need a transit visa.","public_updated_at":"2025-11-01T10:00:00Z"}"#,
                ),
        );

        let report = search_visas(
            Some(mock.clone()),
            VisaLookupQuery {
                country: "UK".to_string(),
                visa_type: None,
                fetch_live: true,
            },
        )
        .await
        .expect("uk visa report");

        assert_eq!(report.country_iso2, "GB");
        assert_eq!(report.live_status.as_deref(), Some("ok"));
        assert_eq!(report.visa_types.len(), 8);
        // Tourist, Business, and DigitalNomad share /standard-visitor -> fetched only once.
        assert_eq!(report.live_summaries.len(), 6);
        assert_eq!(mock.recorded_requests().len(), 6);
    }

    #[tokio::test]
    async fn fetch_visa_summary_stops_cleanly_on_captcha_and_refuses_spoofed_api_url() {
        let captcha_mock = MockFetcher::new().with_status(
            "www.gov.uk/api/content/student-visa",
            403,
            "text/html",
            "<html><title>Attention Required! | Cloudflare</title><body>verify you are human</body></html>",
        );
        let uk_student = lookup_visas("GB", Some(VisaType::Student)).remove(0);
        let res = fetch_visa_summary(&captcha_mock, &uk_student, "2026-12-22")
            .await
            .expect("graceful captcha result");
        assert_eq!(res.status, "captcha_blocked");

        let mut spoofed = uk_student;
        spoofed.json_api_url = Some("https://uk-gov-visa.org/api/student-visa".to_string());
        let err = fetch_visa_summary(&captcha_mock, &spoofed, "2026-12-22").await;
        assert!(err.is_err(), "expected spoofed API URL to be rejected");
    }

    #[tokio::test]
    async fn search_visas_errors_on_empty_or_unknown_country() {
        let empty = search_visas(None, VisaLookupQuery::new("   ")).await;
        assert!(matches!(empty, Err(SocialError::EmptyQuery)));

        let unknown = search_visas(None, VisaLookupQuery::new("Atlantis")).await;
        assert!(matches!(unknown, Err(SocialError::InvalidInput(_))));
    }

    #[test]
    fn additional_country_portals_pass_official_gov_url_validation() {
        assert!(ADDITIONAL_OFFICIAL_GOV_PORTALS.len() >= 10);
        assert!(verify_additional_official_gov_portals());
        for (iso2, url, suffixes) in ADDITIONAL_OFFICIAL_GOV_PORTALS {
            assert!(
                is_official_gov_url(url, suffixes),
                "expected {iso2} portal {url} to pass is_official_gov_url"
            );
            let http_downgrade = url.replacen("https://", "http://", 1);
            assert!(
                !is_official_gov_url(&http_downgrade, suffixes),
                "expected HTTP downgrade for {iso2} to be rejected"
            );
        }
        assert!(!is_official_gov_url(
            "https://immigration-nz.com/",
            &[".govt.nz"]
        ));
        assert!(!is_official_gov_url(
            "https://visa.go.kr.evil.example/",
            &[".go.kr"]
        ));
    }
}
