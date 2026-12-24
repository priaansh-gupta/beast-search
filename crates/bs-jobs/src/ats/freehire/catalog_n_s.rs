// SPDX-License-Identifier: AGPL-3.0-only
//
// Catalog of zero-key, unauthenticated job sources (letters `n`..=`s`) ported from
// `strelov1/freehire` (`internal/ingest/sources/`) — MIT licensed:
// Copyright (c) 2025 strelov1 (https://github.com/strelov1/freehire)

#![forbid(unsafe_code)]

/// Clean, zero-key, unauthenticated job sources (`n`..=`s`).
/// Tuple fields: `(source_name, format, http_method, endpoint_template, notes)`.
pub const SOURCES_N_S: &[(&str, &str, &str, &str, &str)] = &[
    ("neogov", "StaticHtml", "GET", "https://www.%s/careers/home/index?agency=%s&sort=PositionTitle&isDescendingSort=false&page=%d", "neogov adapts NEOGOV career sites (governmentjobs.com and its education vertical schooljobs.com), us"),
    ("netempregos", "RssFeed", "GET", "https://www.net-empregos.com", "Freehire netempregos source (RssFeed)"),
    ("nextflight", "JsonApi", "GET", "", "Freehire nextflight source (JsonApi)"),
    ("njoyn", "JsonLd", "GET", "https://%s.njoyn.com/%s/xweb/xweb.asp", "Freehire njoyn source (JsonLd)"),
    ("nodesk", "RssFeed", "GET", "https://nodesk.co/remote-jobs/index.xml", "nodesk adapts nodesk.co, a remote-jobs board. Boardless (one public RSS feed, no per-tenant board) a"),
    ("northstone", "JsonLd", "GET", "https://<host>/<section>/", "northstone adapts the Northstone Holdings recruiting-brand career sites (e.g. Revun, Langford Staffi"),
    ("nsz", "StaticHtml", "GET", "https://nsz.gov.rs", "Freehire nsz source (StaticHtml)"),
    ("odoo", "JsonLd", "GET", "https://%s/jobs", "odoo adapts self-hosted Odoo recruitment sites (the website_hr_recruitment module). The board is the"),
    ("onapply", "StaticHtml", "GET", "https://<tenant>.onapply.de", "onapply adapts onapply (onapply.de), a German applicant-tracking system for small and mid-sized empl"),
    ("onlyfy", "JsonLd", "GET", "https://<board>.onlyfy.jobs", "Freehire onlyfy source (JsonLd)"),
    ("onstrider", "Sitemap", "GET", "https://www.onstrider.com/sitemap.xml", "onstrider adapts Strider's careers site (www.onstrider.com), a HubSpot-hosted LATAM talent marketpla"),
    ("oorwin", "JsonApi", "GET", "https://<board>.oorwin.com/careers/", "oorwin adapts Oorwin (oorwin.com), an ATS/CRM suite used by IT staffing firms. Each customer's caree"),
    ("opencats", "StaticHtml", "GET", "", "opencats adapts a self-hosted OpenCATS career portal. The board is the portal root: a host, optional"),
    ("optius", "JsonLd", "GET", "https://www.optius.com", "optius adapts Optius (www.optius.com), a Slovenian general job board. It is boardless and an aggrega"),
    ("oracle", "JsonApi", "GET", "https://%s/hcmUI/CandidateExperience/en/sites/%s/job/%s", "oraclePageLimit is the requisition-list page size (the API caps a page well above it)."),
    ("orion", "JsonApi", "GET", "https://www.orionjobs.com/api/recruitment/job/data/", "orion adapts Orion Group (orionjobs.com), an oil & gas / engineering recruitment agency. Boardless:"),
    ("ozon", "StaticHtml", "GET", "https://job-api.ozon.ru/v2/vacancy?page=%d&limit=50", "ozon adapts Ozon's public job API (job-api.ozon.ru), a boardless single-company source. The list end"),
    ("pageup", "StaticHtml", "GET", "https://careers.pageuppeople.com", "pageup adapts PageUp People career sites, a multi-tenant ATS. Every tenant is served keylessly throu"),
    ("pandape", "JsonLd", "GET", "", "Freehire pandape source (JsonLd)"),
    ("paradox", "JsonApi", "GET", "https://<host>/co/<site>/Job?job_id=<id>", "Freehire paradox source (JsonApi)"),
    ("paycom", "JsonApi", "GET", "https://www.paycomonline.net/v4/ats/web.php/portal", "paycomHTTP is the transport surface the Paycom adapter needs: the portal page (raw text, for the emb"),
    ("paycor", "StaticHtml", "GET", "https://recruitingbypaycor.com/career", "paycor adapts Paycor Recruiting career sites. The board is the 32-hex clientId that addresses one em"),
    ("paylocity", "JsonApi", "GET", "https://recruiting.paylocity.com", "paylocity adapts recruiting.paylocity.com career sites. The board is the company GUID (e.g. \"1a06dc7"),
    ("peopleforce", "JsonLd", "GET", "https://%s.peopleforce.io/careers", "peopleforce adapts PeopleForce career sites. The board is the tenant subdomain (e.g. \"gigacloud\"), f"),
    ("peoplesoft", "StaticHtml", "GET", "https://<host>/psc/<site>/<portal>/<node>/c/HRS_HRAM_FL.HRS_CG_SEARCH_FL.GBL", "Freehire peoplesoft source (StaticHtml)"),
    ("phenom", "StaticHtml", "GET", "https://<board>/widgets", "phenom adapts Phenom People career sites (e.g. careers.dhl.com). The board is the"),
    ("posaohr", "StaticHtml", "GET", "https://www.posao.hr", "Freehire posaohr source (StaticHtml)"),
    ("potok", "StaticHtml", "GET", "https://%s.potok.io/open/jobs/", "potok adapts the public career pages Potok (potok.io), a Russian ATS, hosts per tenant at <board>.po"),
    ("powertofly", "JsonApi", "GET", "https://powertofly.com/api/v1/jobs/", "powertofly adapts powertofly.com, a remote/diversity-focused job board. Like the other aggregators i"),
    ("profession", "JsonLd", "GET", "https://www.profession.hu", "profession adapts Profession.hu, Hungary's dominant job board. It is one central catalogue with no p"),
    ("prospective", "JsonLd", "GET", "https://ohws.prospective.ch/public/v1", "Freehire prospective source (JsonLd)"),
    ("ptsecurity", "JsonApi", "GET", "https://ptsecurity.com/about/vacancy/?page=%d", "ptsecurity adapts Positive Technologies' own careers site (ptsecurity.com/about/vacancy/), a"),
    ("pyjamahr", "JsonApi", "GET", "https://api.pyjamahr.com/api/career/jobs/?company_slug=", "pyjamahr adapts PyjamaHR (jobs.pyjamahr.com), an Indian multi-tenant ATS. The board is the tenant's"),
    ("pythonorg", "StaticHtml", "GET", "https://www.python.org", "pythonorg adapts the Python.org job board (python.org/jobs), the Python Software Foundation's"),
    ("quanta", "StaticHtml", "GET", "https://hr.quantatw.com/QuantaRecruit/Home/QueryJob", "quanta adapts Quanta Computer's own recruitment site (hr.quantatw.com), the Taiwan catalogue. Single"),
    ("quickin", "StaticHtml", "GET", "https://api.quickin.io", "quickinMaxPages bounds the page walk; the stop signal is the response's pages count, but this caps a"),
    ("radancy", "Sitemap", "GET", "https://%s/sitemap.xml", "radancy adapts Radancy (TalentBrew) career sites. The board is the career-site host (e.g. \"careers.i"),
    ("rapyd", "JsonLd", "GET", "https://%s/", "rapyd adapts the Rapyd careers site (www.rapyd.net), a self-hosted WordPress/WPBakery section rather"),
    ("realtek", "StaticHtml", "GET", "https://recruit.realtek.com/Job/GetFilterList", "realtek adapts Realtek Semiconductor's own recruitment site (recruit.realtek.com). Single- company a"),
    ("recruiter_co_kr", "StaticHtml", "GET", "https://api-recruiter.recruiter.co.kr", "recruiterCoKR adapts Recruiter (recruiter.co.kr, \"Jobflex\"), Saramin's B2B career-site builder used"),
    ("recruiterflow", "JsonApi", "GET", "https://recruiterflow.com/%s/jobs", "recruiterflow adapts RecruiterFlow agency career pages (recruiterflow.com/<board>/jobs). The board i"),
    ("recruitify", "StaticHtml", "GET", "https://<board>.recruitify.ai", "Freehire recruitify source (StaticHtml)"),
    ("recruitingsolutions", "StaticHtml", "GET", "https://production.api.recruiting-solutions.org/search", "recruitingSolutions adapts career sites built on the recruiting-solutions.org \"Career Site Builder\""),
    ("recrutei", "JsonApi", "GET", "https://api.recrutei.com.br/api/v2/vacancies/per-departments/", "recrutei adapts Recrutei (jobs.recrutei.com.br), a Brazilian multi-tenant ATS. The board is the tena"),
    ("refline", "JsonLd", "GET", "", "Freehire refline source (JsonLd)"),
    ("remjobs", "StaticHtml", "GET", "https://www.remjobs.works", "Freehire remjobs source (StaticHtml)"),
    ("remote100k", "Sitemap", "GET", "https://remote100k.com/sitemap.xml", "remote100k adapts Remote100k (remote100k.com), a remote board of US/Canada/EU postings paying $100k+"),
    ("remotedotcom", "JsonApi", "GET", "https://remote.com/jobs/all?page=%d", "remotedotcom adapts remote.com's public board, a curated remote-jobs aggregator. Boardless (one publ"),
    ("remotejobsfinder", "RssFeed", "GET", "https://remotejobsfinder.co/sitemap_listings_active.xml", "remotejobsfinder adapts remotejobsfinder.co, a US-focused remote/hybrid board whose postings are re-"),
    ("remoteok", "StaticHtml", "GET", "https://remoteok.com/api", "Freehire remoteok source (StaticHtml)"),
    ("remotive", "JsonApi", "GET", "https://remotive.com/api/remote-jobs", "remotive adapts remotive.com, a remote-jobs aggregator. Boardless (one public API, no per-tenant boa"),
    ("remotli", "JsonApi", "GET", "https://remotli.ch/api/jobs?page=%d", "remotli adapts remotli.ch, a Swiss remote-jobs aggregator. Boardless (one public API, no per-tenant"),
    ("rexx", "JsonLd", "GET", "", "rexx adapts rexx systems job portals (rexx-systems.com), a German HR suite whose recruiting module s"),
    ("rippling", "JsonApi", "GET", "https://ats.rippling.com/api/v1/board", "The Rippling public ATS board API answers on two hosts with the same paths and JSON. `ats.rippling.c"),
    ("rostelecom", "JsonApi", "GET", "https://job.rt.ru/backend/api/vacancies?page=%d&size=%d", "rostelecom adapts Rostelecom's careers API (job.rt.ru), a single-company source with no per-tenant b"),
    ("rwb", "JsonApi", "GET", "https://career.rwb.ru/crm-api/api/v1/pub/vacancies?limit=%d&offset=%d", "rwb adapts Wildberries' public career API (career.rwb.ru), a single-company source with no per-tenan"),
    ("sapoemprego", "JsonLd", "GET", "https://emprego.sapo.pt", "Freehire sapoemprego source (JsonLd)"),
    ("saramin", "StaticHtml", "GET", "https://www.saramin.co.kr", "Freehire saramin source (StaticHtml)"),
    ("sber", "JsonApi", "GET", "https://rabota.sber.ru/public/app-candidate-public-api-gateway/api/v1/publications?skip=%d&take=%d", "sber adapts Sber's public candidate API (rabota.sber.ru), a single-company source with no per-tenant"),
    ("scalis", "JsonApi", "GET", "https://%s.scalis.ai/jobs?page=%d&limit=%d&sortBy=SORT_BEST_MATCH", "scalis adapts Scalis, a multi-tenant ATS (<board>.scalis.ai). The board is the tenant subdomain. The"),
    ("schoolspring", "JsonApi", "GET", "https://api.schoolspring.com", "schoolspring adapts SchoolSpring (schoolspring.com), the K-12 education job board PowerSchool"),
    ("seamlesshiring", "StaticHtml", "GET", "", "Freehire seamlesshiring source (StaticHtml)"),
    ("secrettelaviv", "RssFeed", "GET", "https://jobs.secrettelaviv.com/wpjobboard/xml/rss/?filter=active&hide_filled[0]=1", "secrettelaviv adapts Secret Tel Aviv Jobs (jobs.secrettelaviv.com), the job board of the Secret Tel"),
    ("selectel", "JsonApi", "GET", "https://selectel.ru/careers/all/", "selectel adapts Selectel's careers site (selectel.ru/careers), a single-company source with no per-t"),
    ("selfrecruit", "JsonLd", "GET", "https://%s.selfrecruit.ge/", "selfrecruit adapts selfrecruit.ge (\"Self.hr\"), a Georgian-market multi-tenant ATS. The board is the"),
    ("senior", "StaticHtml", "GET", "https://platform.senior.com.br/t/senior.com.br/bridge/1.0/anonymous/rest/hcm/careersmanagercandidate", "senior adapts Senior's \"Portal de Talentos\" recruiting platform (the careersmanager candidate bridge"),
    ("servicepublic", "JsonLd", "GET", "", "Freehire servicepublic source (JsonLd)"),
    ("shine", "Sitemap", "GET", "https://www.shine.com", "Freehire shine source (Sitemap)"),
    ("skipthedrive", "Sitemap", "GET", "https://www.skipthedrive.com", "Freehire skipthedrive source (Sitemap)"),
    ("smartrecruiters", "StaticHtml", "GET", "https://api.smartrecruiters.com/v1/companies", "smartRecruitersBaseURL is the SmartRecruiters public postings API root."),
    ("softgarden", "JsonLd", "GET", "https://%s.softgarden.io/", "Freehire softgarden source (JsonLd)"),
    ("solides", "StaticHtml", "GET", "https://apigw.solides.com.br/jobs/v3/home/vacancy", "solidesBaseURL is the Solides public jobs API. Solides is a broad Brazilian ATS; a company's career"),
    ("solidjobs", "StaticHtml", "GET", "https://solid.jobs/public-api/offers/%s?campaign=", "solidjobs adapts solid.jobs, a Polish job board split into divisions (IT, finance, ...). Not boardle"),
    ("sourceflow", "JsonApi", "GET", "https://<host>/_sf/api/v1/jobs/search.json", "sourceflow adapts recruitment-agency websites built on SourceFlow (sourceflow.co.uk), a UK website p"),
    ("spainjobs", "Sitemap", "GET", "", "Freehire spainjobs source (Sitemap)"),
    ("spark", "JsonApi", "GET", "https://hub.spark.work/api/jobOpenings?pageNumber=%d&pageSize=%d", "spark adapts Spark.work's public career API (hub.spark.work), the ATS behind <workspace>.spark.work"),
    ("speedrun", "JsonApi", "GET", "https://speedrun-talent-network.com/api/v1", "speedrunBaseURL is the a16z speedrun talent-network public API root."),
    ("staffam", "JsonLd", "GET", "https://staff.am", "Freehire staffam source (JsonLd)"),
    ("staffy", "StaticHtml", "GET", "https://jobs.wearestaffy.com/vacantes", "staffy adapts Staffy (jobs.wearestaffy.com), a single recruiting/staffing agency's own job board — b"),
    ("startupandvc", "JsonLd", "GET", "https://www.startupandvc.com/", "startupandvc adapts startupandvc.com's VC jobs board (Webflow). One listing at venture-capital-jobs"),
    ("successfactors", "Sitemap", "GET", "https://%s/job_sitemap.xml", "successfactors adapts SAP SuccessFactors career sites. The board is the career-site"),
    ("swissdevjobs", "JsonApi", "GET", "https://germantechjobs.de", "swissdevjobs adapts SwissDevJobs (swissdevjobs.ch), a Swiss IT-only job board, almost every"),
];

/// Number of clean, zero-key sources in [`SOURCES_N_S`].
pub fn count_n_s() -> usize {
    SOURCES_N_S.len()
}

/// Sources (`n`..=`s`) intentionally skipped due to browser/CAPTCHA/API-key requirements.
/// Tuple fields: `(source_name, reason)`.
pub fn skipped_n_s() -> &'static [(&'static str, &'static str)] {
    &[
        ("naukri", "requires CAPTCHA/Turnstile bypass"),
        ("naukrigulf", "requires headless browser/scrapling"),
        ("occ", "requires headless browser/scrapling; requires CAPTCHA/Turnstile bypass"),
        ("polymer", "requires CAPTCHA/Turnstile bypass"),
        ("pracuj", "requires headless browser/scrapling"),
        ("reed", "requires Reed API key (HTTP Basic Auth)"),
        ("startupjobs", "requires CAPTCHA/Turnstile bypass"),
    ]
}
