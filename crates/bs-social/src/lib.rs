#![forbid(unsafe_code)]
//! Social media, community, academic, and geographic search providers for Beast Search.
//!
//! Exposes [`SocialService`] for clean dispatch from `bs-cli` and `bs-mcp`, alongside
//! modular sub-modules for news, Reddit, YouTube, trend radar, intent discovery,
//! Openverse media, academic papers, startup directories, maps, and social platforms.

pub mod books;
pub mod cache;
pub mod doomscroll;
pub mod intent;
pub mod maps;
pub mod media;
pub mod news;
pub mod news_feeds;
pub mod papers;
pub mod patents;
pub mod platforms;
pub mod reddit;
mod reddit_fallback;
pub mod session;
pub mod startups;
pub mod types;
pub mod util;
pub mod youtube;

#[cfg(test)]
pub(crate) mod test_support;

use std::sync::Arc;

use bs_core::traits::Fetcher;

pub use books::{BookItem, BookQuery, BookSource, dedup_and_rank_books, search_books};
pub use cache::{DEFAULT_CACHE_TTL, FileCache};
pub use doomscroll::{DoomscrollPlatform, DoomscrollQuery, TrendItem, doomscroll};
pub use intent::{IntentItem, IntentKind, IntentQuery, discover_intent};
pub use maps::{MapBackend, MapPlace, MapsQuery, search_maps};
pub use media::{MediaItem, MediaKind, MediaQuery, MediaSource, search_media};
pub use news::{
    FOREX_FACTORY_CALENDAR_URL, ForexFactoryEvent, NewsItem, NewsQuery, NewsSource,
    build_google_news_url, country_language, detect_country_code, fetch_forex_factory_calendar,
    filter_forex_factory_events, parse_forex_factory_events, search_news,
};
pub use news_feeds::{NewsFeedEntry, news_feeds, select_news_feeds};
pub use papers::{PaperItem, PaperQuery, PaperSource, dedup_and_rank_papers, search_papers};
pub use patents::{PatentItem, PatentQuery, build_google_patents_xhr_url, search_patents};
pub use platforms::{
    PlatformKind, PlatformPost, PlatformQuery, search_platform, trim_platform_post_text_only,
};
pub use reddit::{
    RedditComment, RedditPost, RedditSearchQuery, RedditSort, RedditThread, RedditTime,
    fetch_reddit_thread, get_post, search_reddit, trim_comment_text_only, trim_post_text_only,
    user_comments, user_posts,
};
pub use session::SocialSessionConfig;
pub use startups::{StartupDirectory, StartupItem, StartupQuery, search_startups};
pub use types::{
    AuthFallbackConfig, DemandSummary, PlatformDiagnostic, SocialError, SocialResult,
    SocialSearchResponse,
};
pub use youtube::{
    TimestampQuote, TranscriptSegment, YouTubeTranscript, YouTubeVideo, fetch_transcript,
    search_transcript_quotes, search_youtube, watch_channel_rss,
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

    /// Executes `bs maps` (`--osm` default Nominatim/Overpass + Google Maps fallback).
    pub async fn maps(&self, query: MapsQuery) -> SocialResult<SocialSearchResponse<MapPlace>> {
        search_maps(Arc::clone(&self.fetcher), query).await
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
