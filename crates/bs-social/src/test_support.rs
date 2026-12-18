#![forbid(unsafe_code)]
//! Shared mock HTTP fetcher for `bs-social` unit and integration tests.

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use bs_core::error::Result;
use bs_core::traits::{FetchRequest, FetchResponse, Fetcher};
use bytes::Bytes;

/// Route-keyed mock [`Fetcher`] that records all incoming requests.
#[derive(Default)]
pub struct MockFetcher {
    routes: Mutex<Vec<(String, MockReply)>>,
    requests: Mutex<Vec<FetchRequest>>,
}

#[derive(Clone)]
struct MockReply {
    status: u16,
    content_type: String,
    body: Bytes,
}

impl MockFetcher {
    /// Creates an empty mock fetcher.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a JSON 200 OK response for any URL containing `needle`.
    pub fn with_json(self, needle: &str, body: &str) -> Self {
        self.with_status(needle, 200, "application/json", body)
    }

    /// Registers an XML 200 OK response for any URL containing `needle`.
    pub fn with_xml(self, needle: &str, body: &str) -> Self {
        self.with_status(needle, 200, "application/xml", body)
    }

    /// Registers an HTML 200 OK response for any URL containing `needle`.
    pub fn with_html(self, needle: &str, body: &str) -> Self {
        self.with_status(needle, 200, "text/html", body)
    }

    /// Registers a custom status/content-type response for any URL containing `needle`.
    pub fn with_status(self, needle: &str, status: u16, content_type: &str, body: &str) -> Self {
        self.routes.lock().expect("lock").push((
            needle.to_string(),
            MockReply {
                status,
                content_type: content_type.to_string(),
                body: Bytes::from(body.as_bytes().to_vec()),
            },
        ));
        self
    }

    /// Returns a snapshot of all captured requests.
    pub fn recorded_requests(&self) -> Vec<FetchRequest> {
        self.requests.lock().expect("lock").clone()
    }

    /// Asserts that every recorded request had `allow_fallbacks == false`.
    pub fn assert_no_fallbacks(&self) {
        let reqs = self.recorded_requests();
        assert!(!reqs.is_empty(), "expected at least one recorded request");
        for req in reqs {
            assert!(
                !req.allow_fallbacks,
                "expected allow_fallbacks=false for {}",
                req.url
            );
        }
    }
}

#[async_trait]
impl Fetcher for MockFetcher {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse> {
        self.requests.lock().expect("lock").push(request.clone());
        let routes = self.routes.lock().expect("lock");
        let matched = routes
            .iter()
            .find(|(needle, _)| request.url.contains(needle))
            .map(|(_, reply)| reply.clone());

        match matched {
            Some(reply) => Ok(FetchResponse {
                url: request.url,
                status: reply.status,
                content_type: reply.content_type,
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: reply.body,
                title: None,
                text: None,
                elapsed_ms: 1,
            }),
            None => Ok(FetchResponse {
                url: request.url,
                status: 404,
                content_type: "text/plain".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from_static(b"not found"),
                title: None,
                text: None,
                elapsed_ms: 1,
            }),
        }
    }
}

/// Builds a map of counts from recorded URLs (helper for assertions).
#[allow(dead_code)]
pub fn count_by_prefix(reqs: &[FetchRequest], prefixes: &[&str]) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for r in reqs {
        for &p in prefixes {
            if r.url.contains(p) {
                *map.entry(p.to_string()).or_insert(0) += 1;
            }
        }
    }
    map
}
