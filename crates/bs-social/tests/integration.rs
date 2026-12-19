#![forbid(unsafe_code)]
//! Mocked end-to-end integration tests for `SocialService` across all `bs-social` modules.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use bs_core::error::Result;
use bs_core::traits::{FetchRequest, FetchResponse, Fetcher};
use bs_social::{
    DoomscrollQuery, IntentQuery, MapBackend, MapsQuery, MediaKind, MediaQuery, NewsQuery,
    PaperQuery, PlatformDiagnostic, PlatformKind, PlatformQuery, RedditSearchQuery, SocialService,
    StartupQuery,
};
use bytes::Bytes;

#[derive(Default)]
struct IntegrationMock {
    routes: Mutex<Vec<(String, u16, String, Bytes)>>,
    requests: Mutex<Vec<FetchRequest>>,
}

impl IntegrationMock {
    fn new() -> Self {
        Self::default()
    }

    fn route(self, needle: &str, status: u16, content_type: &str, body: &str) -> Self {
        self.routes.lock().expect("lock").push((
            needle.to_string(),
            status,
            content_type.to_string(),
            Bytes::from(body.as_bytes().to_vec()),
        ));
        self
    }

    fn assert_all_no_fallbacks(&self) {
        let reqs = self.requests.lock().expect("lock");
        assert!(!reqs.is_empty());
        for r in reqs.iter() {
            assert!(
                !r.allow_fallbacks,
                "allow_fallbacks must be false: {}",
                r.url
            );
        }
    }
}

#[async_trait]
impl Fetcher for IntegrationMock {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse> {
        self.requests.lock().expect("lock").push(request.clone());
        let routes = self.routes.lock().expect("lock");
        let found = routes
            .iter()
            .find(|(n, _, _, _)| request.url.contains(n))
            .map(|(_, s, c, b)| (*s, c.clone(), b.clone()));
        let (status, content_type, body) = found.unwrap_or_else(|| {
            (
                404,
                "text/plain".to_string(),
                Bytes::from_static(b"not found"),
            )
        });
        Ok(FetchResponse {
            url: request.url,
            status,
            content_type,
            charset: Some("utf-8".to_string()),
            headers: Vec::new(),
            body,
            title: None,
            text: None,
            elapsed_ms: 1,
        })
    }
}

#[tokio::test]
async fn social_service_end_to_end_all_modules() {
    let mock = Arc::new(
        IntegrationMock::new()
            .route(
                "hn.algolia.com",
                200,
                "application/json",
                r#"{"hits":[{"objectID":"1","title":"Show HN: Beast","url":"https://beast.example","author":"dev","points":150,"num_comments":25}]}"#,
            )
            .route("lobste.rs", 200, "application/json", "[]")
            .route(
                "producthunt.com",
                200,
                "application/xml",
                "<rss><channel><item><title>Beast</title><link>https://ph.example/beast</link><description>Fast search</description></item></channel></rss>",
            )
            .route("dev.to", 200, "application/json", "[]")
            .route(
                "gql.hashnode.com",
                200,
                "application/json",
                r#"{"data":{"feed":{"edges":[]}}}"#,
            )
            .route(
                "api.pullpush.io/reddit/search/submission/",
                200,
                "application/json",
                r#"{"data":[{"id":"p1","title":"Alternative to X","subreddit":"rust","author":"u1","score":90,"num_comments":12,"permalink":"/r/rust/comments/p1/alt/","selftext":"details","created_utc":1.0}]}"#,
            )
            .route(
                "arctic-shift.photon-reddit.com/api/posts/search",
                200,
                "application/json",
                r#"{"data":[{"id":"p1","title":"Alternative to X","subreddit":"rust","author":"u1","score":90,"num_comments":1,"permalink":"/r/rust/comments/p1/alt/","selftext":"details","created_utc":1.0}]}"#,
            )
            .route(
                "arctic-shift.photon-reddit.com/api/comments/search",
                200,
                "application/json",
                r#"{"data":[{"id":"c1","parent_id":"t3_p1","author":"u2","body":"Try Beast","score":20,"created_utc":2.0}]}"#,
            )
            .route(
                "youtube.com/results",
                200,
                "text/html",
                r#"<script>var ytInitialData = {"contents":{"videoRenderer":{"videoId":"vid12345678","title":{"simpleText":"Beast Demo"},"ownerText":{"runs":[{"text":"Dev"}]},"viewCountText":{"simpleText":"5,000 views"},"publishedTimeText":{"simpleText":"1 day ago"}}}};</script>"#,
            )
            .route(
                "api.github.com",
                200,
                "application/json",
                r#"{"items":[{"full_name":"ex/beast","html_url":"https://github.com/ex/beast","description":"Search","stargazers_count":500,"forks_count":20,"owner":{"login":"ex"}}]}"#,
            )
            .route(
                "api.openverse.org/v1/audio/",
                200,
                "application/json",
                r#"{"results":[{"id":"a1","title":"Chime","url":"https://ov.example/chime.wav","license":"cc0","category":"sound_effect"}]}"#,
            )
            .route(
                "export.arxiv.org",
                200,
                "application/xml",
                r#"<feed><entry><id>http://arxiv.org/abs/2501.00001</id><title>Neural Search</title><summary>Fast</summary><published>2025-01-01T00:00:00Z</published><author><name>Alice Smith</name></author></entry></feed>"#,
            )
            .route("api.openalex.org", 200, "application/json", r#"{"results":[]}"#)
            .route("api.semanticscholar.org", 200, "application/json", r#"{"data":[]}"#)
            .route("ebi.ac.uk/europepmc", 200, "application/json", r#"{"resultList":{"result":[]}}"#)
            .route(
                "yc-oss.github.io",
                200,
                "application/json",
                r#"[{"name":"BeastAI","one_liner":"Fast search","website":"https://beast.example","batch":"W25"}]"#,
            )
            .route(
                "nominatim.openstreetmap.org",
                200,
                "application/json",
                r#"[{"osm_type":"node","osm_id":1,"name":"HQ","display_name":"SF, CA","lat":"37.77","lon":"-122.41","class":"office","type":"company"}]"#,
            )
            .route(
                "html.duckduckgo.com",
                200,
                "text/html",
                r#"<html><body><a class="result__a" href="https://x.com/ex/status/1">Post</a><div class="result__snippet">Hello</div></body></html>"#,
            )
            .route(
                "google.com/maps",
                403,
                "text/html",
                "forbidden",
            ),
    );

    let svc = SocialService::new(mock.clone());

    assert!(
        !svc.news(NewsQuery::new("beast"))
            .await
            .unwrap()
            .items
            .is_empty()
    );
    assert!(
        !svc.reddit(RedditSearchQuery::new("beast"))
            .await
            .unwrap()
            .items
            .is_empty()
    );
    assert_eq!(
        svc.reddit_thread("/r/rust/comments/p1/alt/", 2, 10)
            .await
            .unwrap()
            .comments
            .len(),
        1
    );
    assert_eq!(svc.youtube("beast", 5).await.unwrap().items.len(), 1);
    assert!(
        !svc.doomscroll(DoomscrollQuery::new("beast"))
            .await
            .unwrap()
            .items
            .is_empty()
    );
    assert!(
        !svc.intent(IntentQuery::new("beast"))
            .await
            .unwrap()
            .items
            .is_empty()
    );

    let mut mq = MediaQuery::new("chime");
    mq.kind = MediaKind::Audio;
    assert_eq!(svc.media(mq).await.unwrap().items.len(), 1);
    assert_eq!(
        svc.papers(PaperQuery::new("neural"))
            .await
            .unwrap()
            .items
            .len(),
        1
    );
    assert!(
        !svc.startups(StartupQuery::new("beast"))
            .await
            .unwrap()
            .items
            .is_empty()
    );
    assert_eq!(svc.maps(MapsQuery::new("SF")).await.unwrap().items.len(), 1);

    let mut gmaps = MapsQuery::new("SF");
    gmaps.backend = MapBackend::GoogleMaps;
    let gres = svc.maps(gmaps).await.unwrap();
    assert!(matches!(
        gres.warnings.first(),
        Some(PlatformDiagnostic::AuthRequired { .. })
    ));

    assert_eq!(
        svc.platform(PlatformQuery::new(PlatformKind::X, "beast"))
            .await
            .unwrap()
            .items
            .len(),
        1
    );

    mock.assert_all_no_fallbacks();
}
