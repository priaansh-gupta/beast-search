// SPDX-License-Identifier: AGPL-3.0-only
// Catalog metadata derived from public ATS endpoint specifications.
// Source directory: internal/ingest/sources/ (files t-z and non-a-z).
// Zero mandatory API keys; unauthenticated public endpoints only.

#![forbid(unsafe_code)]

/// Clean, zero-key, unauthenticated job sources (t-z).
/// Tuple format: (name, format, http_method, endpoint_template, notes).
pub const SOURCES_T_Z: &[(&str, &str, &str, &str, &str)] = &[
    (
        "taleez",
        "JsonApi",
        "GET",
        "https://taleez.com/apply/<token",
        "taleez adapts Taleez (taleez.com), a French ATS that publishes each opening at https://taleez.com/apply/<token>.",
    ),
    (
        "talentadore",
        "JsonApi",
        "GET",
        "https://ats.talentadore.com/positions/%s/json?v=2",
        "talentadoreFeedURL templates TalentAdore Hire's public positions feed.",
    ),
    (
        "talentbrew",
        "JsonLd",
        "GET",
        "https://<board",
        "talentbrew adapts Radancy's TalentBrew career sites.",
    ),
    (
        "talentclue",
        "JsonApi",
        "POST",
        "https://api.talentclue.com/jswidget-ajax/jswidget/jobs/",
        "talentclue adapts Talent Clue, a Spanish ATS whose customers publish their openings at https://<tenant>.talentclue.com.",
    ),
    (
        "talenthr",
        "NextData",
        "GET",
        "https://jobs.talenthr.io",
        "talenthr adapts TalentHR (talenthr.io), a multi-tenant ATS.",
    ),
    (
        "talentlyft",
        "Sitemap",
        "GET",
        "https://%s.talentlyft.com/sitemap.xml",
        "talentlyft adapts TalentLyft career sites.",
    ),
    (
        "talentsoft",
        "StaticHtml",
        "GET",
        "https://<board> (talentsoft.go)",
        "talentsoft adapts Talentsoft career sites (Cegid Talent, formerly Talentsoft).",
    ),
    (
        "talentstorm",
        "JsonApi",
        "GET",
        "https://api.talentstorm.de/api/v1/joboffers/basic/",
        "talentstorm adapts talentstorm (talentstorm.de, by ontavio), a German ATS for mid-sized employers whose career site live",
    ),
    (
        "taleo",
        "JsonApi",
        "POST",
        "https://%s/careersection/%s/jobsearch.ftl?lang=en",
        "taleo adapts Oracle Taleo Enterprise career sites.",
    ),
    (
        "taleobe",
        "RssFeed",
        "GET",
        "https://tbe.taleo.net/ats/servlet/Rss?",
        "taleobe adapts Oracle Taleo Business Edition (TBE), the small-business product on <pod>.tbe.taleo.net.",
    ),
    (
        "tbank",
        "Sitemap",
        "POST",
        "https://www.tbank.ru/storage/career/sitemaps/sitemap.xml",
        "tbank adapts T-Bank's careers site, a single-company source with no per-tenant board id (boardless).",
    ),
    (
        "teamex",
        "JsonApi",
        "POST",
        "https://api.teamex.io/api/jts/global/filter?pageSize=%d&pageIndex=%d",
        "teamex adapts teamex.io, a global talent marketplace.",
    ),
    (
        "teamtailor",
        "JsonLd",
        "GET",
        "https://%s/",
        "teamtailor adapts Teamtailor career sites.",
    ),
    (
        "techinasia",
        "JsonApi",
        "POST",
        "https://www.techinasia.com/jobs/search",
        "techInAsia adapts the Tech in Asia job board (techinasia.com/jobs), a Southeast Asian startup board whose postings each",
    ),
    (
        "techreferrals",
        "Sitemap",
        "GET",
        "https://techreferrals\\.in/p/([a-f0-9]{8",
        "Freehire techreferrals source adapter",
    ),
    (
        "techtree",
        "Sitemap",
        "GET",
        "https://jobs.techtree.dev/sitemap.xml",
        "techtree adapts jobs.techtree.dev, a boardless, multi-company job board (it stays in the source facet; each posting's co",
    ),
    (
        "tecla",
        "JsonApi",
        "GET",
        "https://api.tecla.io/api/jobs/getPublicJobs/?page=%d",
        "tecla adapts app.tecla.io, a remote-only marketplace of LatAm engineering vacancies.",
    ),
    (
        "telegramcareers",
        "StaticHtml",
        "GET",
        "https://telegram.org/jobs",
        "telegramcareers adapts Telegram's official jobs page (telegram.org/jobs), a single, hand-maintained page (boardless, one",
    ),
    (
        "tencent",
        "JsonApi",
        "GET",
        "https://careers.tencent.com/tencentcareer/api/post/Query",
        "tencent adapts Tencent's own careers site, careers.tencent.com — the mainland-China experienced-hire catalogue.",
    ),
    (
        "10ml",
        "JsonLd",
        "GET",
        "https://10ml.com",
        "tenml adapts 10ML's own careers page (10ml.com/careers), a single-company source with no per-tenant board id (boardless)",
    ),
    (
        "tenstreet",
        "JsonApi",
        "GET",
        "https://pulse.tenstreet.com/share_app_show_active_jobs.php?…",
        "tenstreet adapts Tenstreet's 'Pulse' share pages, the public job pages of a recruiting platform used almost entirely by",
    ),
    (
        "thehub",
        "Sitemap",
        "GET",
        "https://thehub.io/sitemap.xml",
        "thehub adapts thehub.io, a Nordic startup job board.",
    ),
    (
        "themuse",
        "Sitemap",
        "GET",
        "https://www.themuse.com/sitemap.xml",
        "themuse adapts themuse.com, a well-known-brands job aggregator (US-heavy).",
    ),
    (
        "tochka",
        "Sitemap",
        "GET",
        "https://hr.tochka.com/sitemap.xml",
        "tochka adapts Tochka Bank's own careers site (hr.tochka.com), a single-company source with no per-tenant board id (board",
    ),
    (
        "topco",
        "JsonApi",
        "GET",
        "https://top.co/careers",
        "topco adapts top.co, the careers board of the TOP (TON/Open Platform) ecosystem.",
    ),
    (
        "torre",
        "Sitemap",
        "GET",
        "https://torre.ai/sitemap-index.xml",
        "torre adapts Torre (torre.ai), a Latin-American-born talent marketplace whose postings each name their own employer.",
    ),
    (
        "traffit",
        "JsonApi",
        "GET",
        "https://%s.traffit.com/public/an/list/?limit=%d&offset=%d",
        "traffit adapts Traffit career sites.",
    ),
    (
        "trakstar",
        "RssFeed",
        "GET",
        "https://%s.hire.trakstar.com/jobfeeds/%s",
        "trakstar adapts the Trakstar Hire (formerly Recruiterbox) public RSS job feed.",
    ),
    (
        "trinethire",
        "StaticHtml",
        "GET",
        "https://app.trinethire.com",
        "trinethire adapts TriNet Hire (app.trinethire.com), the applicant tracker TriNet bundles with its US PEO.",
    ),
    (
        "trudvsem",
        "JsonApi",
        "GET",
        "https://opendata.trudvsem.ru/api/v1/vacancies/region/%s",
        "trudvsem adapts opendata.trudvsem.ru — the open-data API of 'Работа России', the Russian federal employment service's jo",
    ),
    (
        "turijobs",
        "NextData",
        "GET",
        "https://<board> (turijobs.go)",
        "turijobs adapts Turijobs (www.turijobs.com), Spain's hospitality and tourism job board: hotel chains, restaurants and tr",
    ),
    (
        "2gis",
        "JsonLd",
        "GET",
        "https://job.2gis.ru",
        "twogis adapts the 2GIS careers site (job.2gis.ru), a single-company source with no per-tenant board id (boardless).",
    ),
    (
        "tyomarkkinatori",
        "JsonApi",
        "POST",
        "https://tyomarkkinatori.fi/api/jobpostingfulltext/search/v2/search",
        "tyomarkkinatori adapts Job Market Finland (tyomarkkinatori.fi), the Finnish national job portal run by KEHA-keskus.",
    ),
    (
        "uber",
        "Sitemap",
        "GET",
        "https://jobs.uber.com/en/jobs/sitemap.xml",
        "uber adapts Uber's public careers site (jobs.uber.com), a Next.js/RSC app whose HTML routes sit behind a Cloudflare bot-",
    ),
    (
        "ukg",
        "JsonApi",
        "POST",
        "https://%s/%s/JobBoard/%s/JobBoardView/LoadSearchResults",
        "ukg adapts UKG Pro Recruiting career sites (formerly UltiPro).",
    ),
    (
        "ukgready",
        "JsonApi",
        "GET",
        "https://%s/ta/rest/ui/recruitment/companies/%%7C%s/job-requisitions",
        "ukgready adapts UKG Ready career sites (formerly Kronos Workforce Ready, still served from SaaSHR-era hosts).",
    ),
    (
        "umantis",
        "StaticHtml",
        "GET",
        "https://%s/Jobs/All",
        "umantis adapts Abacus Umantis career sites (SwissHR's applicant-tracking product).",
    ),
    (
        "undutchables",
        "Sitemap",
        "GET",
        "https://undutchables.nl/sitemaps-1-section-vacancies-1-sitemap.xml",
        "undutchables adapts undutchables.nl, a Dutch recruitment agency placing foreign-language speakers in the Netherlands and",
    ),
    (
        "unstop",
        "JsonApi",
        "GET",
        "https://unstop.com/api/public/opportunity/search-result",
        "unstop adapts Unstop (unstop.com), the Indian student and early-career platform.",
    ),
    (
        "uzum",
        "Sitemap",
        "GET",
        "https://people.uzum.com/sitemap.xml",
        "uzum adapts Uzum's careers site (people.uzum.com), a single-company source with no per-tenant board id (boardless).",
    ),
    (
        "vagas",
        "JsonLd",
        "GET",
        "https://www.vagas.com.br/vagas-de-?ordenar_por=mais_recentes&pagina=%d",
        "vagas adapts vagas.com.br, a large Brazilian national job board.",
    ),
    (
        "velorahr",
        "JsonApi",
        "GET",
        "https://api.velorahr.com/api/public/career-site/",
        "velorahr adapts Velora HR, a Spanish ATS whose customers publish career sites at https://<tenant>.career.velorahr.com/<s",
    ),
    (
        "vention",
        "JsonLd",
        "GET",
        "https://%s/api/v2/pages/?type=join_vacancy.VacancyPage&fields=*&limit=%d",
        "vention adapts Vention's careers site (join.ventionteams.com), the iTechArt rebrand.",
    ),
    (
        "vietnamworks",
        "JsonApi",
        "POST",
        "https://ms.vietnamworks.com/job-search/v1.0/search",
        "vietnamworks adapts VietnamWorks (vietnamworks.com), Vietnam's largest job board.",
    ),
    (
        "viterbit",
        "StaticHtml",
        "GET",
        "https://<board",
        "viterbit adapts the career sites of Viterbit, a Spanish ATS (staffing firms, hospitals, consultancies, NGOs) whose custo",
    ),
    (
        "vk",
        "JsonApi",
        "GET",
        "https://team.vk.company/career/api/v2/vacancies/?limit=50&offset=0",
        "vk adapts VK's public careers API (team.vk.company), a single-company source with no per-tenant board id (boardless).",
    ),
    (
        "vouch",
        "StaticHtml",
        "GET",
        "https://vouch.careers",
        "vouch adapts vouch.careers, a referral-driven careers platform.",
    ),
    (
        "werecruit",
        "JsonApi",
        "GET",
        "https://careers.werecruit.io",
        "werecruit adapts careers.werecruit.io career sites.",
    ),
    (
        "werkenvoornederland",
        "Sitemap",
        "GET",
        "https://www.werkenvoornederland.nl/sitemap-vacatures.xml",
        "werkenVoorNederland adapts Werken voor Nederland (www.werkenvoornederland.nl), the job site of the Dutch central governm",
    ),
    (
        "weworkremotely",
        "RssFeed",
        "GET",
        "https://weworkremotely.com/remote-jobs.rss",
        "weworkremotely adapts weworkremotely.com, a remote-jobs board.",
    ),
    (
        "whatjobs",
        "JsonApi",
        "GET",
        "https://api.whatjobs.com/api/v1/jobs.json",
        "whatjobs adapts the WhatJobs FeedAPI, a CPC network where freehire is a publisher.",
    ),
    (
        "work180",
        "Sitemap",
        "GET",
        "https://work180.com",
        "work180 adapts WORK180 (work180.com), a job board that lists only the postings of employers it has endorsed as supportin",
    ),
    (
        "workable",
        "JsonApi",
        "GET",
        "https://apply.workable.com/api/v1/widget/accounts",
        "workableBaseURL is the Workable public job-board widget API root.",
    ),
    (
        "workablemarketplace",
        "JsonApi",
        "GET",
        "https://jobs.workable.com/api/v1/companies",
        "workableMarketplaceBaseURL is the Workable public marketplace API root.",
    ),
    (
        "workday",
        "JsonApi",
        "POST",
        "https://%s/%s%s",
        "workdayPageLimit is Workday's max listing page size.",
    ),
    (
        "workforceaustralia",
        "JsonApi",
        "GET",
        "https://www.workforceaustralia.gov.au",
        "workforceaustralia adapts Workforce Australia (workforceaustralia.gov.au), the Australian government's job board.",
    ),
    (
        "workingnomads",
        "JsonApi",
        "GET",
        "https://www.workingnomads.com/api/exposed_jobs/",
        "workingnomads adapts workingnomads.com, a remote-jobs aggregator.",
    ),
    (
        "workllama",
        "JsonApi",
        "POST",
        "https://hiring.workllama.com/wl-jobs-svc/api/anon",
        "workllama adapts WorkLLama-powered candidate portals (<code>.workllama.com), a multi-tenant hourly-workforce ATS whose t",
    ),
    (
        "workstream",
        "StaticHtml",
        "GET",
        "https://www.workstream.us",
        "workstream adapts Workstream (www.workstream.us), the hourly/frontline ATS restaurants, retail, care homes and franchise",
    ),
    (
        "workwise",
        "Sitemap",
        "GET",
        "https://www.workwise.io",
        "workwise adapts Workwise (www.workwise.io), a German recruiting platform: employers publish postings that candidates app",
    ),
    (
        "wpyoast",
        "Sitemap",
        "GET",
        "https://%s/sitemap.xml",
        "wpyoast adapts WordPress career sites built on the WP Job Manager plugin with a Yoast SEO sitemap (e.g.",
    ),
    (
        "wttj",
        "JsonApi",
        "POST",
        "https://www.welcometothejungle.com/api/env",
        "wttj adapts Welcome to the Jungle (welcometothejungle.com), a large European job board that lists postings from many emp",
    ),
    (
        "wuzzuf",
        "JsonApi",
        "GET",
        "https://wuzzuf.net/",
        "wuzzuf adapts WUZZUF (wuzzuf.net), Egypt's largest general job board, whose postings each name their own employer — most",
    ),
    (
        "x5",
        "JsonApi",
        "GET",
        "https://rabota.x5.ru/vacancy/api/v1/public/vacancies?page=%d&page_size=%d",
        "x5 adapts X5 Group's career site (rabota.x5.ru), a single-company source with no per-tenant board id (boardless).",
    ),
    (
        "xing",
        "Sitemap",
        "GET",
        "https://www.xing.com",
        "xing adapts XING Jobs (www.xing.com/jobs), the DACH region's professional-network job board: postings from tens of thous",
    ),
    (
        "yandex",
        "JsonApi",
        "GET",
        "https://yandex.%s/jobs/api/publications",
        "yandex adapts Yandex's public jobs API (yandex.ru/jobs and yandex.com/jobs).",
    ),
    (
        "yandexcrowd",
        "JsonApi",
        "GET",
        "https://crowd.yandex.ru/vacancies",
        "yandexcrowd adapts Yandex Crowd's public vacancy catalogue (crowd.yandex.ru/vacancies) — the gig/support arm of Yandex:",
    ),
    (
        "zohorecruit",
        "JsonApi",
        "GET",
        "https://<board> (zoho.go)",
        "zoho adapts Zoho Recruit career sites.",
    ),
];

/// Skipped files (internal helpers, mandatory API keys, login walls, anti-bot gates).
const SKIPPED_T_Z: &[(&str, &str)] = &[
    (
        "talentsoft_partition",
        "Internal partition helper for talentsoft.go",
    ),
    (
        "twplace",
        "Internal Traditional-Chinese place dictionary helper",
    ),
    (
        "usajobs",
        "Requires mandatory USAJOBS_API_KEY Authorization-Key header",
    ),
    (
        "wellfound",
        "Anti-bot 403 to plain HTTP; requires Scrapling impersonating fetcher",
    ),
    (
        "workatastartup",
        "Requires WAAS_SSO_KEY login cookie or session Algolia key",
    ),
    ("workday_facets", "Internal facet helper for workday.go"),
];

/// Returns the number of clean, zero-key sources in this shard.
pub fn count_t_z() -> usize {
    SOURCES_T_Z.len()
}

/// Returns the skipped files and reasons in this shard.
pub fn skipped_t_z() -> &'static [(&'static str, &'static str)] {
    SKIPPED_T_Z
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_t_z_is_populated() {
        assert_eq!(count_t_z(), 68);
        assert_eq!(skipped_t_z().len(), 6);
        for (name, fmt, method, url, note) in SOURCES_T_Z {
            assert!(!name.is_empty());
            assert!(!fmt.is_empty());
            assert!(*method == "GET" || *method == "POST");
            assert!(url.starts_with("http"));
            assert!(!note.is_empty());
        }
    }
}
