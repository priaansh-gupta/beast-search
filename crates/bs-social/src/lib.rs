#![forbid(unsafe_code)]
//! Social media, community, academic, and geographic search providers for Beast Search.
//!
//! Exposes [`SocialService`] for clean dispatch from `bs-cli` and `bs-mcp`, alongside
//! modular sub-modules for news, Reddit, YouTube, trend radar, intent discovery,
//! Openverse media, academic papers, startup directories, maps, and social platforms.

pub mod academia;
pub mod academia_data;
pub mod bio;
pub mod books;
pub mod cache;
pub mod communities;
pub mod deals;
pub mod doomscroll;
pub mod events_calc;
pub mod grants;
pub mod intent;
pub mod investors;
pub mod legal;
pub mod maps;
pub mod markets;
pub mod media;
pub mod music;
pub mod news;
pub mod news_feeds;
pub mod papers;
pub mod patents;
pub mod platforms;
pub mod prospects;
pub mod reddit;
mod reddit_fallback;
pub mod safety;
pub mod session;
pub mod shop;
pub mod signals;
pub mod sponsors;
pub mod startups;
pub mod types;
pub mod util;
pub mod visas;
pub mod youtube;

#[cfg(test)]
pub(crate) mod test_support;

use std::sync::Arc;

use bs_core::traits::Fetcher;

pub use bio::{
    BIO_DISCLAIMER, ChemblSummary, PdbEntry, PubChemCompound, UniProtEntry, fetch_chembl_molecules,
    fetch_pubchem_compound, fetch_rcsb_pdb, fetch_uniprot, parse_chembl_activities_json,
    parse_chembl_molecules_json, parse_pubchem_compound_json, parse_rcsb_pdb_json,
    parse_uniprot_json,
};
pub use books::{
    BookItem, BookOverlayEntry, BookQuery, BookSource, dedup_and_rank_books, load_books_overlay,
    load_books_overlay_from, search_books,
};
pub use cache::{DEFAULT_CACHE_TTL, FileCache};
pub use communities::{
    CommunitiesQuery, CommunitiesReport, CommunityHit, CommunityOverlayEntry, CommunityPlatform,
    WhatsAppChannelOg, discover_communities,
};
pub use deals::{
    BLOCKED_COUPON_FARM_DOMAINS, CHEAPSHARK_DEALS_URL, CHEAPSHARK_REDIRECT_BASE, DEAL_DISCLAIMER,
    DEALNEWS_RSS_URL, DEFAULT_DEALS_LIMIT, DealCategory, DealItem, DealsQuery, DealsReport,
    MAX_DEALS_LIMIT, OZBARGAIN_DEALS_RSS_URL, VerifiedStatus, build_cheapshark_url,
    build_official_offer_urls, deals_subreddits, is_blocked_coupon_farm, parse_cheapshark_deals,
    parse_community_deal_rss, search_deals,
};
pub use doomscroll::{DoomscrollPlatform, DoomscrollQuery, TrendItem, doomscroll};
pub use events_calc::{
    BudgetLineItem, BudgetSplitRequest, BudgetSplitResult, DEFAULT_CONTINGENCY_PCT,
    DEFAULT_EGRESS_BUFFER_PCT, EventType, RfpKind, RfpRequest, SQFT_TO_SQM, VenueLayoutRequest,
    VenueLayoutResult, VenueLayoutStyle, calculate_event_budget, calculate_venue_layout,
    format_cents, generate_rfp_markdown,
};
pub use grants::{
    AcceleratorEntry, CC_BY_4_ATTRIBUTION, ConfidenceLevel, EligibilityScore, FundedQuery,
    FundedSource, FundingOpportunity, FundingQuery, FundingSource, LaunchDirectoryEntry,
    StartupMode, StartupProfile, export_opportunities_ics, score_eligibility, search_accelerators,
    search_funded_precedents, search_funding, search_launch_directories,
};
pub use intent::{IntentItem, IntentKind, IntentQuery, discover_intent};
pub use investors::{
    DirectoryDiscoveryLink, IARD_ADVISERINFO_SEARCH_URL, INVESTORS_OVERLAY_COLLECTION,
    INVESTORS_OVERLAY_NAME, InvestorHit, InvestorOverlayEntry, InvestorQuery, InvestorSignalSource,
    InvestorsReport, SEC_EDGAR_EFTS_URL, SEC_EDGAR_USER_AGENT, SEC_MIN_INTERVAL_MS,
    SecRateGovernor, build_colaeb_url, build_directory_links, build_findfunding_url,
    build_fishtank_url, build_iard_form_adv_url, build_nfx_signal_url, build_openvc_url,
    build_sec_efts_request, build_sec_efts_url, dedup_and_rank_investors,
    default_investor_overlay_entries, discover_investors, fetch_sec_edgar_form_c,
    fetch_sec_edgar_form_d, load_investors_overlay, load_investors_overlay_from,
    parse_sec_efts_response, score_investor_hit,
};
pub use legal::{
    AU_LEGISLATION_RSS_URL, CA_SCC_RSS_URL, DE_GESETZE_RSS_URL, DE_RECHTSPRECHUNG_RSS_URL,
    DEFAULT_LEGAL_LIMIT, ECFR_SEARCH_API_URL, ECFR_TITLES_API_URL, ECHR_HUDOC_RSS_URL,
    EURLEX_OJ_RSS_URL, EURLEX_SPARQL_URL, FEDERAL_REGISTER_API_URL, GOVINFO_BILLS_RSS_URL,
    GOVINFO_FR_RSS_URL, JP_EGOV_V2_URL, LEGAL_DISCLAIMER, LEGAL_SOURCE_REGISTRY, LegalDocument,
    LegalJurisdiction, LegalQuery, LegalReport, LegalSourceEntry, LegalSourceKind, MAX_LEGAL_LIMIT,
    UK_FIND_CASE_LAW_ATOM_URL, UK_LEGISLATION_ATOM_URL, build_ecfr_search_url,
    build_ecfr_titles_url, build_egov_jp_url, build_eurlex_sparql_query,
    build_federal_register_url, list_legal_sources, parse_ecfr_search_json, parse_egov_jp_json,
    parse_eurlex_sparql_json, parse_federal_register_json, parse_legal_feed_xml, search_legal,
};
pub use maps::{
    DB_TRANSPORT_REST_BASE_URL, MapBackend, MapPlace, MapPreset, MapsQuery, OSRM_PUBLIC_ROUTE_URL,
    RouteSummary, RoutingProfile, SBB_OPENDATA_BASE_URL, TRANSIT_POLITE_MIN_INTERVAL_MS,
    TransitConnection, TransitRouteLeg, VALHALLA_PUBLIC_ROUTE_URL, build_db_journeys_url,
    build_osrm_route_url, build_preset_overpass_ql, build_sbb_connections_url,
    build_valhalla_route_url, maps_query_for_preset, parse_db_journeys_json, parse_osrm_route_json,
    parse_sbb_connections_json, parse_valhalla_route_json, search_maps,
};
pub use media::{
    MediaItem, MediaKind, MediaOverlayEntry, MediaQuery, MediaSource, OptionalMediaEnvSpec,
    load_media_overlay, load_media_overlay_from, optional_media_env_vars, search_media,
};
pub use music::{
    APPLE_ITUNES_ATTRIBUTION, CoverArt, CoverImage, CoverThumbnails, EXCLUDED_SOURCES, LrcLine,
    MUSIC_USER_AGENT, MusicItem, MusicKind, MusicLyrics, MusicQuery, MusicReport,
    OptionalMusicEnvSpec, RADIO_BROWSER_MIRRORS, RadioStation, WikidataEntity,
    optional_music_env_vars, search_music,
};
pub use news::{
    CHOKEPOINT_REGISTRY, ChokepointInfo, DEFAULT_MAX_ITEMS, FOREX_FACTORY_CALENDAR_URL, FeedFormat,
    ForexFactoryEvent, GDELT_DOC_API_URL, INTEL_SOURCE_REGISTRY, IntelCategory, IntelDiagnostic,
    IntelError, IntelItem, IntelQuery, IntelReport, IntelResult, IntelSourceEntry, NewsItem,
    NewsQuery, NewsSource, RiskLevel, TrendTopic, aggregate_trends, build_gdelt_doc_url,
    build_google_news_url, classify_risk, country_language, dedupe_items, detect_chokepoints,
    detect_country_code, fetch_forex_factory_calendar, fetch_gdelt_intel, fetch_intel_brief,
    filter_forex_factory_events, intel, list_sources, normalize_title_key, normalize_url_key,
    parse_feed_xml, parse_forex_factory_events, parse_gdelt_doc_json, search_news,
    sources_by_category,
};
pub use news_feeds::{
    NewsFeedEntry, NewsFeedOverlayEntry, load_news_overlay, load_news_overlay_from, news_feeds,
    news_feeds_with_overlay, select_news_feeds,
};
pub use papers::{
    BIORXIV_MAX_WINDOW_DAYS, MAX_OA_DOC_BYTES, OaDocResult, PaperItem, PaperOverlayEntry,
    PaperQuery, PaperSource, dedup_and_rank_papers, download_oa_doc, fetch_and_extract_oa_doc,
    fetch_oa_bytes, load_papers_overlay, load_papers_overlay_from, ncbi_api_key, ncbi_rate_limiter,
    normalize_nct_id, parse_biorxiv_json, parse_clinical_trials_json, parse_pubmed_efetch_xml,
    sanitize_oa_filename, search_papers, validate_biorxiv_date_range,
};
pub use patents::{PatentItem, PatentQuery, build_google_patents_xhr_url, search_patents};
pub use platforms::{
    PlatformKind, PlatformPost, PlatformQuery, search_platform, trim_platform_post_text_only,
};
pub use prospects::{
    DEVTO_ARTICLES_URL, GLEIF_API_URL, HN_ALGOLIA_SEARCH_URL, ITUNES_REVIEWS_RSS_BASE,
    LEADS_OVERLAY_COLLECTION, LEADS_OVERLAY_NAME, LeadOverlayEntry, OSM_OVERPASS_URL, ProspectMode,
    ProspectSignal, ProspectSource, ProspectsQuery, ProspectsReport, REDDIT_SEARCH_URL,
    SAFETY_POLICY, SEC_EDGAR_EFTS_URL as PROSPECTS_SEC_EDGAR_EFTS_URL,
    SEC_EDGAR_USER_AGENT as PROSPECTS_SEC_EDGAR_USER_AGENT, STACKEXCHANGE_SEARCH_URL,
    build_appstore_reviews_url, build_ats_board_urls, build_devto_signal_url,
    build_gleif_signal_url, build_hn_signal_url, build_osm_overpass_ql, build_reddit_signal_url,
    build_sec_edgar_signal_url, build_stackexchange_signal_url, dedup_and_rank_signals,
    default_lead_overlay_entries, discover_prospects, is_safe_public_signal_url,
    load_leads_overlay, load_leads_overlay_from, parse_appstore_reviews_signals,
    parse_ats_jobs_signals, parse_devto_signals, parse_gleif_signals, parse_hn_signals,
    parse_osm_signals, parse_reddit_signals, parse_sec_edgar_signals, parse_stackexchange_signals,
    sanitize_public_text,
};
pub use reddit::{
    ForumOverlayEntry, RedditComment, RedditPost, RedditSearchQuery, RedditSort, RedditThread,
    RedditTime, disabled_forum_source_ids, fetch_reddit_thread, get_post, load_forums_overlay,
    load_forums_overlay_from, search_reddit, trim_comment_text_only, trim_post_text_only,
    user_comments, user_posts,
};
pub use safety::{
    CFPB_COMPLAINTS_URL, CPSC_RECALLS_URL, DAILYMED_SPLS_URL, DEFAULT_SAFETY_LIMIT,
    FoodSafetyScore, FoodScoreBreakdown, HEALTH_CANADA_RECALLS_URL, MAX_SAFETY_LIMIT,
    MEDICAID_NADAC_URL, NHTSA_RECALLS_URL, OPEN_FOOD_FACTS_PRODUCT_URL, OPENFDA_BASE_URL,
    OpenFdaEndpoint, RXNORM_DRUGS_URL, SAFETY_DISCLAIMER, SAFETY_SOURCE_REGISTRY, SafetyCategory,
    SafetyQuery, SafetyRecord, SafetyRegion, SafetyReport, SafetySourceEntry, UK_FSA_ALERTS_URL,
    build_cfpb_complaints_url, build_cpsc_recall_url, build_dailymed_spl_url,
    build_health_canada_recalls_url, build_nadac_url, build_nhtsa_recalls_url,
    build_open_food_facts_product_url, build_openfda_endpoint_url,
    build_openfda_endpoint_url_with_key, build_openfda_enforcement_url, build_rxnorm_drugs_url,
    build_uk_fsa_alerts_url, calculate_yuka_score, fda_api_key, fetch_openfda_endpoint,
    list_safety_sources, normalize_safety_country, openfda_rate_limiter,
    parse_cfpb_complaints_json, parse_cpsc_recall_json, parse_dailymed_spl_json,
    parse_health_canada_json, parse_nadac_json, parse_nhtsa_recalls_json,
    parse_open_food_facts_score, parse_openfda_endpoint_json, parse_openfda_enforcement_json,
    parse_rxnorm_drugs_json, parse_safety_feed_xml, parse_uk_fsa_alerts_json, region_for_country,
    search_safety,
};
pub use session::SocialSessionConfig;
pub use shop::{
    ComparisonLink, DEFAULT_SHOP_LIMIT, FRANKFURTER_LATEST_URL, FX_CACHE_TTL, FxRates,
    MAX_SHOP_LIMIT, MarketplaceDiagnostic, OPEN_PRICES_API_URL, OpenFactsDb, OpenPriceRecord,
    SHOP_MAX_BYTES, SHOP_TIMEOUT_MS, SHOP_USER_AGENT, ShopKind, ShopProduct, ShopQuery, ShopReport,
    UPCITEMDB_KEY_ENV, WIKIDATA_SPARQL_URL, WikidataGtinMatch, build_flight_comparison_links,
    build_open_facts_product_url, build_open_facts_search_url, build_open_prices_url,
    build_train_comparison_links, build_upcitemdb_url, build_wikidata_gtin_sparql,
    build_wikidata_gtin_url, detect_gated_marketplace, fetch_fx_rates, parse_frankfurter_fx,
    parse_open_facts_product, parse_open_facts_search, parse_open_prices_response,
    parse_upcitemdb_response, parse_wikidata_gtin_response, search_shop, shop_api_get,
    upcitemdb_api_key,
};
pub use signals::{
    BuyerStage, EventCluster, SocialEvent, TWO_WEEKS_SECS, cluster_events_with_decay,
    score_sentiment, tag_buyer_stage,
};
pub use sponsors::{
    GITHUB_SPONSORS_BASE_URL, OPENCOLLECTIVE_GRAPHQL_V2_URL, PROPUBLICA_NONPROFITS_SEARCH_URL,
    SponsorHit, SponsorSignalSource, SponsorsQuery, SponsorsReport, discover_sponsors,
};
pub use startups::{
    StartupDirectory, StartupItem, StartupOverlayEntry, StartupQuery, load_startups_overlay,
    load_startups_overlay_from, search_startups,
};
pub use types::{
    AuthFallbackConfig, DemandSummary, PlatformDiagnostic, SocialError, SocialResult,
    SocialSearchResponse,
};
pub use visas::{
    VISA_DISCLAIMER, VisaLiveSummary, VisaLookupQuery, VisaPortalRecord, VisaReport, VisaType,
    fetch_visa_summary, is_official_gov_url, list_visa_portals, lookup_visas,
    parse_gov_uk_visa_json, search_visas,
};
pub use youtube::{
    COMPACT_STT_SUPPORTED_LANGUAGES, CaptionTrack, CompactSttConfig, MediaSidecarConfig,
    PodcastEpisodeMeta, TimestampQuote, TranscriptSegment, VideoChapter, YouTubeOEmbed,
    YouTubeTranscript, YouTubeVideo, YouTubeVideoDetails, compact_stt_hook, dedup_rolling_segments,
    fetch_media_oembed, fetch_oembed, fetch_transcript, is_compact_stt_language_supported,
    list_caption_tracks, media_sidecar_hook, parse_description_chapters, parse_podcast_rss,
    parse_srt, parse_storyboard_url, parse_thumbnail_urls, parse_video_details, parse_webvtt,
    search_transcript_quotes, search_youtube, top_replayed_peaks, watch_channel_rss,
};

/// Unified facade for `bs-cli` and `bs-mcp` to dispatch all social/community searches.
#[derive(Clone)]
pub struct SocialService {
    fetcher: Arc<dyn Fetcher>,
}

impl SocialService {
    /// Creates a new [`SocialService`] backed by an SSRF-safe [`Fetcher`].
    #[must_use]
    pub fn new(fetcher: Arc<dyn Fetcher>) -> Self {
        Self { fetcher }
    }

    /// Returns a reference to the underlying [`Fetcher`].
    #[must_use]
    pub fn fetcher(&self) -> &Arc<dyn Fetcher> {
        &self.fetcher
    }

    /// Executes `bs news` across HN Algolia, Lobsters, Product Hunt, Dev.to, Hashnode, and RSS/Atom.
    pub async fn news(&self, query: NewsQuery) -> SocialResult<SocialSearchResponse<NewsItem>> {
        search_news(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs reddit` subreddit or global `.json` search.
    pub async fn reddit(
        &self,
        query: RedditSearchQuery,
    ) -> SocialResult<SocialSearchResponse<RedditPost>> {
        search_reddit(Arc::clone(&self.fetcher), query).await
    }

    /// Extracts a Reddit thread and nested comment tree via `.json` or Arctic Shift.
    pub async fn reddit_thread(
        &self,
        url_or_permalink: &str,
        max_depth: usize,
        max_comments: usize,
    ) -> SocialResult<RedditThread> {
        fetch_reddit_thread(
            Arc::clone(&self.fetcher),
            url_or_permalink,
            max_depth,
            max_comments,
        )
        .await
    }

    /// Fetches a Reddit post and its top comments with optional `text_only` trimming.
    pub async fn reddit_post(
        &self,
        url_or_permalink: &str,
        max_depth: usize,
        max_comments: usize,
        text_only: bool,
    ) -> SocialResult<RedditThread> {
        get_post(
            Arc::clone(&self.fetcher),
            url_or_permalink,
            max_depth,
            max_comments,
            text_only,
        )
        .await
    }

    /// Fetches a Reddit user's recent submissions via Arctic Shift.
    pub async fn reddit_user_posts(
        &self,
        username: &str,
        limit: usize,
        text_only: bool,
    ) -> SocialResult<SocialSearchResponse<RedditPost>> {
        user_posts(Arc::clone(&self.fetcher), username, limit, text_only).await
    }

    /// Fetches a Reddit user's recent comments via Arctic Shift.
    pub async fn reddit_user_comments(
        &self,
        username: &str,
        limit: usize,
        text_only: bool,
    ) -> SocialResult<SocialSearchResponse<RedditComment>> {
        user_comments(Arc::clone(&self.fetcher), username, limit, text_only).await
    }

    /// Executes zero-API-key `bs youtube` search via `ytInitialData`.
    pub async fn youtube(
        &self,
        query: &str,
        limit: usize,
    ) -> SocialResult<SocialSearchResponse<YouTubeVideo>> {
        search_youtube(Arc::clone(&self.fetcher), query, limit).await
    }

    /// Watches a YouTube channel's Atom RSS feed.
    pub async fn youtube_channel_rss(
        &self,
        channel_id: &str,
        limit: usize,
    ) -> SocialResult<Vec<YouTubeVideo>> {
        watch_channel_rss(Arc::clone(&self.fetcher), channel_id, limit).await
    }

    /// Extracts `--transcript` captions and optional timestamped quote matches.
    pub async fn youtube_transcript(
        &self,
        video_id_or_url: &str,
        preferred_lang: Option<&str>,
        quote_query: Option<&str>,
    ) -> SocialResult<YouTubeTranscript> {
        fetch_transcript(
            Arc::clone(&self.fetcher),
            video_id_or_url,
            preferred_lang,
            quote_query,
        )
        .await
    }

    /// Executes `bs doomscroll` concurrent multi-platform trend radar.
    pub async fn doomscroll(
        &self,
        query: DoomscrollQuery,
    ) -> SocialResult<SocialSearchResponse<TrendItem>> {
        doomscroll(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs intent` pain-point and alternative discovery.
    pub async fn intent(
        &self,
        query: IntentQuery,
    ) -> SocialResult<SocialSearchResponse<IntentItem>> {
        discover_intent(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs books` across legal open-access book indexes (Open Library, Internet Archive, DOAB, OpenStax, Gutendex, Google Books).
    pub async fn books(&self, query: BookQuery) -> SocialResult<SocialSearchResponse<BookItem>> {
        search_books(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs media` across Openverse, Wikimedia Commons, Internet Archive, and Iconify.
    pub async fn media(&self, query: MediaQuery) -> SocialResult<SocialSearchResponse<MediaItem>> {
        search_media(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs papers` across arXiv, OpenAlex, Semantic Scholar, and Europe PMC.
    pub async fn papers(&self, query: PaperQuery) -> SocialResult<SocialSearchResponse<PaperItem>> {
        search_papers(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs patents` zero-key Google Patents search with dork fallback.
    pub async fn patents(
        &self,
        query: PatentQuery,
    ) -> SocialResult<SocialSearchResponse<PatentItem>> {
        search_patents(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs startups` across YC, Show HN, and Product Hunt.
    pub async fn startups(
        &self,
        query: StartupQuery,
    ) -> SocialResult<SocialSearchResponse<StartupItem>> {
        search_startups(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs communities` zero-key community discovery.
    pub async fn communities(&self, query: CommunitiesQuery) -> SocialResult<CommunitiesReport> {
        discover_communities(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs music` zero-key CC0/open music search.
    pub async fn music(&self, query: MusicQuery) -> SocialResult<MusicReport> {
        search_music(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs sponsors` zero-key public-signal sponsor discovery.
    pub async fn sponsors(&self, query: SponsorsQuery) -> SocialResult<SponsorsReport> {
        discover_sponsors(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs investors` zero-key public-signal investor discovery.
    pub async fn investors(&self, query: InvestorQuery) -> SocialResult<InvestorsReport> {
        discover_investors(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs shop` zero-key open product/barcode lookup, FX conversion, and travel deep links.
    pub async fn shop(&self, query: ShopQuery) -> SocialResult<ShopReport> {
        search_shop(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs deals` zero-key deal discovery with SEO coupon-farm blocking.
    pub async fn deals(&self, query: DealsQuery) -> SocialResult<DealsReport> {
        search_deals(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs visas` official government visa portal lookup (with optional live summary).
    pub async fn visas(&self, query: VisaLookupQuery) -> SocialResult<VisaReport> {
        search_visas(Some(Arc::clone(&self.fetcher)), query).await
    }

    /// Executes `bs maps` (`--osm` default Nominatim/Overpass + Google Maps fallback).
    pub async fn maps(&self, query: MapsQuery) -> SocialResult<SocialSearchResponse<MapPlace>> {
        search_maps(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs prospects` ethical public-signal discovery (`b2b`/`b2c`).
    pub async fn prospects(&self, query: ProspectsQuery) -> SocialResult<ProspectsReport> {
        discover_prospects(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs legal` zero-key official legal/regulatory/case-law search.
    pub async fn legal(&self, query: LegalQuery) -> SocialResult<LegalReport> {
        search_legal(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs safety` zero-key recalls, health labels, complaints, and food scores.
    pub async fn safety(&self, query: SafetyQuery) -> SocialResult<SafetyReport> {
        search_safety(Arc::clone(&self.fetcher), query).await
    }

    /// Executes `bs x`, `bs linkedin`, `bs insta`, or `bs tiktok`.
    pub async fn platform(
        &self,
        query: PlatformQuery,
    ) -> SocialResult<SocialSearchResponse<PlatformPost>> {
        search_platform(Arc::clone(&self.fetcher), query).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockFetcher;

    #[tokio::test]
    async fn social_service_dispatches_cleanly() {
        let mock = Arc::new(
            MockFetcher::new()
                .with_json("hn.algolia.com", r#"{"hits":[]}"#)
                .with_json("lobste.rs", "[]")
                .with_xml("producthunt.com", "<rss><channel></channel></rss>")
                .with_json("dev.to", "[]")
                .with_json("gql.hashnode.com", r#"{"data":{"feed":{"edges":[]}}}"#),
        );
        let svc = SocialService::new(mock);
        let res = svc
            .news(NewsQuery::new("rust"))
            .await
            .expect("service news");
        assert_eq!(res.query, "rust");
    }
}
