#![forbid(unsafe_code)]
//! Entity, handle, and domain pivot OSINT engine for Beast Search.
//!
//! Provides five zero-API-key modules:
//! 1. **Declarative handle/site-signature checker** ([`sites`])
//! 2. **IANA RDAP bootstrap & domain lookup** ([`rdap`])
//! 3. **Passive certificate transparency subdomains via `crt.sh`** ([`ct`])
//! 4. **Wappalyzer-compatible technology stack fingerprinting** ([`tech`])
//! 5. **Public Threat-Intel IOC feed & lookup** ([`ioc`])

pub mod analysis;
pub mod contact;
pub mod ct;
pub mod error;
pub mod ioc;
pub mod rdap;
pub mod recon;
pub mod sec;
pub mod sites;
mod sites_types;
pub mod tech;

use std::sync::Arc;

use bs_core::Fetcher;
use serde::{Deserialize, Serialize};

pub use analysis::{
    BioPivots, ConfidenceScore, ConfidenceSignals, ConfidenceVerdict, DeclarativeMatcher,
    InvestigationSnapshot, MatcherCondition, MatcherInput, MatcherKind, PageBaseline,
    Soft404Comparison, compare_against_baseline, encode_base64_wrapped, evaluate_matcher,
    evaluate_matchers, extract_bio_pivots, extract_html_title, extract_recursive_pivots,
    favicon_hash_mmh3, is_login_redirect_url, murmurhash3_x86_32, score_handle_confidence,
};

pub use contact::{
    ContactConfidence, ContactRecord, DomainContactReport, MxProviderHint, classify_mx_provider,
    extract_public_contacts_from_html, generate_email_pattern_hints, normalize_e164,
    parse_humans_txt, parse_security_txt,
};
pub use ct::{
    CERTSPOTTER_BASE_URL, CRT_SH_BASE_URL, CtReport, CtSubdomain, HACKERTARGET_BASE_URL,
    certspotter_url, crt_sh_url, hackertarget_url, lookup_subdomains, parse_certspotter_response,
    parse_crt_sh_response, parse_hackertarget_response,
};
pub use error::{OsintError, Result};
pub use ioc::{
    ClassifiedIdentifier, IdentifierKind, IocCheckResult, IocEntry, IocFeedReport, IocType,
    IocWindow, SecretFinding, TWEETFEED_BASE_URL, check_hash, check_ip, check_url,
    classify_identifier, detect_secrets_in_text, detect_secrets_with_allowlist, fetch_iocs,
    filter_iocs, match_hash, match_ip, match_url, normalize_ioc_hash, normalize_ioc_ip,
    normalize_ioc_url, parse_tweetfeed_body, parse_tweetfeed_csv, parse_tweetfeed_json,
    tweetfeed_url,
};
pub use rdap::{
    IANA_RDAP_BOOTSTRAP_URL, RdapBootstrap, RdapContact, RdapRecord, extract_rdap_contacts,
    fetch_bootstrap, lookup_domain, lookup_domain_with_bootstrap, normalize_domain,
    parse_rdap_domain,
};
pub use recon::{
    BGPKIT_BASE_URL, BgpkitPrefixRecord, CLOUDFLARE_DOH_EGRESS_URL, CLOUDFLARE_TRACE_URL,
    COMMON_CRAWL_INDEX_BASE_URL, CommonCrawlRecord, EgressTraceInfo, FRAMETRACE_BASE_URL,
    FrameTraceRecord, GLEIF_LEI_BASE_URL, GleifLeiRecord, IPINFO_JSON_URL, MAX_THREAT_FEED_BYTES,
    OPENFEC_BASE_URL, OpenFecCommittee, PEERINGDB_BASE_URL, PassiveEgressCheckDescriptor,
    PassiveEgressCheckKind, PeeringDbNetwork, RIPESTAT_BASE_URL, RipeStatNetworkInfo,
    URLSCAN_BASE_URL, UrlScanHit, WAYBACK_CDX_BASE_URL, WaybackSnapshot, XPOSEDORNOT_BASE_URL,
    XposedOrNotReport, bgpkit_asn_search_url, bgpkit_pfx2as_url, common_crawl_index_url,
    frametrace_lookup_url, gleif_lei_url, gleif_search_name_url, openfec_committee_search_url,
    parse_bgpkit_pfx2as, parse_cloudflare_trace, parse_common_crawl_cdxj,
    parse_frametrace_response, parse_gleif_lei_response, parse_openfec_committees,
    parse_peeringdb_net, parse_ripestat_network_info, parse_urlscan_search, parse_wayback_cdx_json,
    parse_xposedornot_response, passive_egress_descriptors, peeringdb_net_by_asn_url,
    ripestat_asn_overview_url, ripestat_network_info_url, urlscan_search_url, wayback_cdx_url,
    xposedornot_check_email_url,
};
pub use sites::{
    CompiledSiteRule, HandleCheckOptions, HandleCheckResult, HandleStatus, MAX_RUNTIME_RULES_BYTES,
    SiteRegistry, SiteSignature,
};
pub use tech::{TechDetection, TechFingerprinter, TechReport, TechRule};

/// Combined domain pivot result across RDAP, certificate transparency, and tech fingerprinting.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainPivotReport {
    /// Canonical domain name queried.
    pub domain: String,
    /// RDAP registration record, or error string if unavailable.
    pub rdap: Option<RdapRecord>,
    /// Passive CT subdomains report, or `None` if unavailable.
    pub ct: Option<CtReport>,
    /// Detected technology stack for `https://<domain>`, or `None` if unavailable.
    pub tech: Option<TechReport>,
    /// Non-fatal warnings from individual pivot sources.
    pub warnings: Vec<String>,
}

/// High-level facade bundling the built-in site registry and tech fingerprinter.
#[derive(Debug, Clone)]
pub struct OsintEngine {
    sites: SiteRegistry,
    tech: TechFingerprinter,
}

impl OsintEngine {
    /// Constructs an engine using the built-in `sites.json` and `tech_fingerprints.json`.
    pub fn builtin() -> Result<Self> {
        Ok(Self {
            sites: SiteRegistry::builtin()?,
            tech: TechFingerprinter::builtin()?,
        })
    }

    /// Returns a reference to the loaded [`SiteRegistry`].
    #[must_use]
    pub fn sites(&self) -> &SiteRegistry {
        &self.sites
    }

    /// Returns a reference to the loaded [`TechFingerprinter`].
    #[must_use]
    pub fn tech(&self) -> &TechFingerprinter {
        &self.tech
    }

    /// Checks `handle` across declarative site signatures with bounded concurrency.
    pub async fn check_handle<F: Fetcher + 'static>(
        &self,
        fetcher: Arc<F>,
        handle: &str,
        options: &HandleCheckOptions,
    ) -> Result<Vec<HandleCheckResult>> {
        self.sites.check_handle(fetcher, handle, options).await
    }

    /// Runs an RDAP lookup for `domain` via IANA bootstrap resolution.
    pub async fn rdap<F: Fetcher>(&self, fetcher: &F, domain: &str) -> Result<RdapRecord> {
        rdap::lookup_domain(fetcher, domain).await
    }

    /// Discovers passive certificate transparency subdomains for `domain`.
    pub async fn subdomains<F: Fetcher>(&self, fetcher: &F, domain: &str) -> Result<CtReport> {
        ct::lookup_subdomains(fetcher, domain).await
    }

    /// Fingerprints the technology stack at `url`.
    pub async fn fingerprint_url<F: Fetcher>(&self, fetcher: &F, url: &str) -> Result<TechReport> {
        self.tech.scan_url(fetcher, url).await
    }

    /// Runs RDAP, `crt.sh`, and homepage tech fingerprinting for `domain`,
    /// collecting partial results and recording warnings for any failed leg.
    pub async fn pivot_domain<F: Fetcher>(
        &self,
        fetcher: &F,
        domain: &str,
    ) -> Result<DomainPivotReport> {
        let clean = normalize_domain(domain)
            .ok_or_else(|| OsintError::InvalidInput(format!("invalid domain `{domain}`")))?;
        let mut warnings = Vec::new();

        let rdap = match rdap::lookup_domain(fetcher, &clean).await {
            Ok(r) => Some(r),
            Err(e) => {
                warnings.push(format!("rdap: {e}"));
                None
            }
        };

        let ct = match ct::lookup_subdomains(fetcher, &clean).await {
            Ok(c) => Some(c),
            Err(e) => {
                warnings.push(format!("crt.sh: {e}"));
                None
            }
        };

        let homepage = format!("https://{clean}/");
        let tech = match self.tech.scan_url(fetcher, &homepage).await {
            Ok(t) => Some(t),
            Err(e) => {
                warnings.push(format!("tech: {e}"));
                None
            }
        };

        Ok(DomainPivotReport {
            domain: clean,
            rdap,
            ct,
            tech,
            warnings,
        })
    }
}
