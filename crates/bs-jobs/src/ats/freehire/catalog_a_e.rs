//! Freehire job source catalog (adapters `a`–`e`).
//!
//! SPDX-License-Identifier: AGPL-3.0-only
//!
//! Catalog metadata derived from `strelov1/freehire` (MIT License):
//! https://github.com/strelov1/freehire

#![forbid(unsafe_code)]

/// Clean, zero-key, unauthenticated job source adapters (`a`–`e`).
///
/// Tuple layout: `(name, format, method, endpoint_or_url_template, notes)`.
pub const SOURCES_A_E: &[(&str, &str, &str, &str, &str)] = &[
    ("aarivi", "Sitemap", "GET", "https://aarivi", "boardless, aggregator"),
    ("academictransfer", "Sitemap", "GET", "https://www.academictransfer.com/sitemap-vacancies.xml", "boardless, aggregator, json-ld"),
    ("adp", "JsonApi", "GET", "https://workforcenow.adp.com/mascsr/default/careercenter/public/events/staffing/v1/job-requisitions", "per-tenant"),
    ("adpmyjobs", "JsonApi", "GET", "https://myjobs.adp.com/public/staffing/v1/career-site/%s", "per-tenant"),
    ("aijobs", "StaticHtml", "POST", "https://aijobs.net", "boardless, aggregator"),
    ("airswift", "Sitemap", "GET", "https://www.airswift.com/sitemap.xml", "boardless, json-ld"),
    ("alfabank", "JsonApi", "GET", "https://job.alfabank.ru/api/vacancies?skip=%d&take=%d", "boardless"),
    ("alibaba", "JsonApi", "POST", "https://talent.alibaba.com/position/search", "boardless"),
    ("alignerr", "NextData", "GET", "https://www.alignerr.com/jobs", "boardless"),
    ("amazon", "JsonApi", "GET", "https://www.amazon.jobs/en/search.json?result_limit=%d&offset=%d&sort=recent", "boardless"),
    ("apple", "JsonApi", "POST", "https://jobs.apple.com/api/v1/search", "boardless"),
    ("applicantstack", "JsonLd", "GET", "https://%s.applicantstack.com/x/openings", "per-tenant"),
    ("applitrack", "RssFeed", "GET", "https://www.applitrack.com/saskatoon/onlineapp/jobpostings/view.asp?AppliTrackJobId=739", "json-ld"),
    ("appone", "JsonApi", "GET", "https://jobs.appone.com/api/portal/v1/companyjobposts/", "json-ld"),
    ("arbeitnow", "JsonApi", "GET", "https://www.arbeitnow.com/api/job-board-api", "boardless, aggregator"),
    ("arbeitsagentur", "JsonApi", "GET", "https://rest.arbeitsagentur.de/jobboerse/jobsuche-service/pc/v6/jobs", "public X-API-Key jobboerse-jobsuche"),
    ("arc", "NextData", "POST", "https://api.arc.dev/p/job-posts/search", "boardless, aggregator"),
    ("asus", "StaticHtml", "GET", "https://recruit.asus.com/Jobs?page=", "boardless"),
    ("authenticjobs", "Sitemap", "GET", "https://authenticjobs.com/job-sitemap.xml", "boardless, aggregator, json-ld"),
    ("avature", "Sitemap", "GET", "https://%s/careers/sitemap_index.xml", "per-tenant"),
    ("aviasales", "JsonApi", "GET", "https://vacancies-app.aviasales.ru/api/vacancies", "boardless"),
    ("avito", "Sitemap", "GET", "https://career.avito.com/sitemap.xml", "boardless, json-ld"),
    ("awwwards", "JsonLd", "GET", "https://www.awwwards.com", "boardless, aggregator"),
    ("bairesdev", "JsonApi", "GET", "https://talent.bairesdev.com/", "boardless, json-ld"),
    ("bayt", "JsonLd", "GET", "https://www.bayt.com", "aggregator"),
    ("beehire", "JsonApi", "GET", "https://beehire (per-tenant host)", "per-tenant"),
    ("beesite", "JsonApi", "GET", "https://beesite (per-tenant host)", "json-ld"),
    ("berlinstartupjobs", "Sitemap", "GET", "https://berlinstartupjobs.com", "boardless, aggregator"),
    ("betterteam", "JsonApi", "GET", "https://%s.betterteam.com/", "json-ld"),
    ("bizneo", "JsonLd", "GET", "https://%s/jobs?page=%d", "per-tenant"),
    ("braintrust", "StaticHtml", "GET", "https://app.usebraintrust.com", "boardless, aggregator"),
    ("brassring", "JsonApi", "POST", "https://sjobs.brassring.com/TGnewUI/Search/Home/Home?partnerid=25416&siteid=6007", "per-tenant"),
    ("briefhq", "JsonApi", "GET", "https://briefhq (per-tenant host)", "json-ld"),
    ("builtin", "JsonLd", "GET", "https://builtin.com", "boardless, aggregator"),
    ("bullhorn", "JsonApi", "GET", "https://public-rest%s.bullhornstaffing.com/rest-services/%s/search/JobOrder", "per-tenant"),
    ("bumeran", "JsonApi", "POST", "https://www.bumeran.com.ar", "boardless, aggregator"),
    ("cadremploi", "Sitemap", "GET", "https://cadremploi (per-tenant host)", "boardless, aggregator, json-ld"),
    ("cake", "JsonApi", "POST", "https://api.cake.me/api/client/v1/jobs", "boardless, aggregator"),
    ("careerplug", "JsonLd", "GET", "https://%s/", "per-tenant"),
    ("careersgov", "JsonApi", "GET", "https://raw.githubusercontent.com/opengovsg/careersgovsg-jobs-data/main/data/job-listings.json", "boardless, aggregator"),
    ("careerspage", "JsonLd", "GET", "https://%s.careers-page.com/", "per-tenant"),
    ("catho", "Sitemap", "GET", "https://www.catho.com.br", "boardless, aggregator, json-ld"),
    ("catsone", "StaticHtml", "GET", "https://%s/careers", "per-tenant"),
    ("cbop", "JsonApi", "POST", "https://oferty.praca.gov.pl/portal-api/v3/oferta/wyszukiwanie?page=%d&size=%d", "boardless, aggregator"),
    ("charityjob", "JsonLd", "GET", "https://charityjob (per-tenant host)", "boardless, aggregator"),
    ("clearancejobs", "Sitemap", "GET", "https://www.clearancejobs.com", "boardless, aggregator, json-ld"),
    ("clearedjobs", "Sitemap", "GET", "https://clearedjobs (per-tenant host)", "boardless, aggregator, json-ld"),
    ("cleverstaff", "JsonApi", "GET", "https://cleverstaff.net/hr/public/getAllOpenVacancy?alias=%s", "per-tenant"),
    ("clinch", "Sitemap", "GET", "https://%s/sitemap.xml", "per-tenant"),
    ("cncity", "StaticHtml", "GET", "https://cncity (per-tenant host)", "per-tenant"),
    ("comeet", "JsonApi", "GET", "https://www.comeet.com/jobs/", "per-tenant"),
    ("compleo", "Sitemap", "GET", "https://jobs.compleo.app/sitemap.xml", "json-ld"),
    ("computrabajo", "JsonLd", "GET", "https://computrabajo (per-tenant host)", "aggregator"),
    ("concludis", "JsonApi", "GET", "https://<board", "json-ld"),
    ("cornerstone", "JsonApi", "POST", "https://%s.csod.com/ux/ats/careersite/1/home?c=%s", "per-tenant"),
    ("coveto", "RssFeed", "GET", "https://<board", "json-ld"),
    ("crelate", "JsonApi", "GET", "https://jobs.crelate.com/api/candidateportal/GetAllJobs?", "aggregator"),
    ("crossover", "JsonApi", "GET", "https://profile-api.crossover.com/pipelines?status=Active", "boardless, aggregator"),
    ("cryptocurrencyjobs", "JsonLd", "GET", "https://cryptocurrencyjobs.co/index.xml", "boardless, aggregator"),
    ("cryptojobslist", "NextData", "GET", "https://cryptojobslist (per-tenant host)", "boardless, aggregator"),
    ("cutshort", "XmlFeed", "GET", "https://cutshort-job-feed-data.s3.ap-southeast-1.amazonaws.com/jobs_data_for_freehire.xml", "boardless, aggregator"),
    ("cvbankas", "Sitemap", "GET", "https://www.cvbankas.lt", "boardless, aggregator, json-ld"),
    ("cvonline", "NextData", "GET", "https://www.cv.lv", "aggregator, json-ld"),
    ("cvwarehouse", "JsonApi", "GET", "https://jobpage.cvwarehouse.com/?companyGuid=<board", "per-tenant"),
    ("darwinbox", "JsonApi", "POST", "https://darwinbox (per-tenant host)", "per-tenant"),
    ("dassault", "XmlFeed", "GET", "https://www.3ds.com/apisearch/card_search_api?lang=en", "boardless"),
    ("dataart", "Sitemap", "GET", "https://www.dataart.team/sitemap.xml", "boardless, json-ld"),
    ("dayforce", "JsonApi", "POST", "https://jobs.dayforcehcm.com/en-US/dcrusa/join-us", "json-ld"),
    ("deel", "Sitemap", "GET", "https://jobs.deel.com/%s", "json-ld"),
    ("devglobaljobs", "JsonApi", "GET", "https://devglobaljobs.com/api/v1/jobs", "boardless, aggregator"),
    ("dice", "JsonApi", "GET", "https://www.dice.com", "boardless, aggregator, json-ld"),
    ("digitalrecruiters", "JsonApi", "POST", "https://api.digitalrecruiters.com", "json-ld"),
    ("djinni", "JsonApi", "GET", "https://djinni.co/jobs/?", "boardless, aggregator, json-ld"),
    ("dodo", "JsonApi", "GET", "https://job-site-backend.dodo-ai-platform.io/api/v1/vacancies", "boardless"),
    ("domclick", "JsonApi", "GET", "https://career.domclick.ru/api/v1/vacancy/", "boardless"),
    ("dou", "XmlFeed", "GET", "https://jobs.dou.ua", "boardless, aggregator"),
    ("dover", "JsonApi", "GET", "https://app.dover.com/api/v1", "unauthenticated GET (Turnstile only on apply)"),
    ("dribbble", "JsonLd", "GET", "https://dribbble.com", "boardless, aggregator"),
    ("dsml", "Sitemap", "GET", "https://dsml.kz/sitemap.xml", "boardless, aggregator, json-ld"),
    ("dualoo", "Sitemap", "GET", "https://dualoo (per-tenant host)", "boardless, aggregator, json-ld"),
    ("dvinci", "JsonApi", "GET", "https://<host", "per-tenant"),
    ("dynamitejobs", "Sitemap", "GET", "https://dynamitejobs.com/sitemap/index.xml", "boardless, aggregator, json-ld"),
    ("earcu", "RssFeed", "GET", "https://%s/jobs/rss", "json-ld"),
    ("easycruit", "JsonLd", "GET", "https://<board", "per-tenant"),
    ("echojobs", "Sitemap", "GET", "https://echojobs.io/sitemap.xml", "boardless, aggregator, json-ld"),
    ("edjoin", "JsonApi", "GET", "https://www.edjoin.org", "aggregator, json-ld"),
    ("efinancialcareers", "JsonApi", "GET", "https://job-search-api.efinancialcareers.com/v1/efc/jobs/search", "boardless, aggregator"),
    ("eightfold", "JsonApi", "GET", "https://%s/api/pcsx/search?domain=%s&query=&start=%d&num=%d&sort_by=relevance", "per-tenant"),
    ("eightythousandhours", "JsonApi", "POST", "https://jobs.80000hours.org/", "boardless, aggregator, public Algolia key scraped from page"),
    ("emagine", "JsonApi", "POST", "https://portal-api.emagine.org/api/JobAds/Search", "boardless"),
    ("employercareers", "StaticHtml", "GET", "https://www.banuba.com/careers", "per-tenant"),
    ("emply", "JsonApi", "POST", "https://<host", "per-tenant"),
    ("empregos", "JsonApi", "POST", "https://gatewayb2c.empregos.com.br/searchjob/v2/elastic/search", "boardless, aggregator, json-ld"),
    ("energyjobline", "Sitemap", "GET", "https://www.energyjobline.com/sitemap.xml", "boardless, aggregator, json-ld"),
    ("engage", "JsonApi", "GET", "https://en-gage.net", "aggregator"),
    ("englishjobsgermany", "Sitemap", "GET", "https://englishjobsgermany.com/sitemap.xml", "boardless, aggregator"),
    ("enlizt", "JsonLd", "GET", "https://%s.enlizt.me/", "per-tenant"),
    ("epam", "NextData", "GET", "https://%s/sitemap.xml.gz", "json-ld"),
    ("eploy", "Sitemap", "GET", "https://eploy (per-tenant host)", "json-ld"),
    ("epreselec", "StaticHtml", "GET", "https://<board", "per-tenant"),
    ("erecruiter", "JsonApi", "GET", "https://skk.erecruiter.pl", "per-tenant"),
    ("ess", "JsonApi", "POST", "https://apigateway-prod-www-prod.apps.ess.gov.si/iskalnik-po-pdm/v1/delovno-mesto", "boardless, aggregator"),
];

/// Skipped files/adapters (`a`–`e`) and the reason each was excluded.
const SKIPPED_A_E: &[(&str, &str)] = &[
    ("brregime", "Internal Brazil regime classification helper, not a job source adapter"),
    ("civilservicejobs", "CAPTCHA gate detected (ProtectCaptcha=1 / id=\"captcha-form\")"),
    ("classify", "Internal job classification helper, not a job source adapter"),
    ("clinch_egress", "Internal egress/transport helper for clinch adapter, not a standalone source"),
    ("config", "Internal source configuration loader, not a job source adapter"),
    ("extraroot", "Internal extra-root sitemap helper, not a standalone job source adapter"),
];

/// Number of kept adapters in [`SOURCES_A_E`].
#[must_use]
pub fn count_a_e() -> usize {
    SOURCES_A_E.len()
}

/// Skipped adapters (`a`–`e`) with exclusion reasons.
#[must_use]
pub fn skipped_a_e() -> &'static [(&'static str, &'static str)] {
    SKIPPED_A_E
}
