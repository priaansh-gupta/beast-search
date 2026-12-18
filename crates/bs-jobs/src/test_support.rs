#![forbid(unsafe_code)]
//! Deterministic mock [`Fetcher`] and [`SearchProvider`] helpers for unit tests.

use std::sync::Mutex;

use async_trait::async_trait;
use bs_core::error::{BeastError, Result};
use bs_core::traits::{
    FetchRequest, FetchResponse, Fetcher, SearchHit, SearchProvider, SearchResult,
};
use bytes::Bytes;

pub struct MockFetcher {
    routes: Vec<(String, u16, String, String)>,
    pub requests: Mutex<Vec<String>>,
}

impl MockFetcher {
    pub fn new() -> Self {
        Self {
            routes: Vec::new(),
            requests: Mutex::new(Vec::new()),
        }
    }

    pub fn with_json(mut self, url_substring: &str, body: &str) -> Self {
        self.routes.push((
            url_substring.to_string(),
            200,
            "application/json".to_string(),
            body.to_string(),
        ));
        self
    }

    #[allow(dead_code)]
    pub fn with_xml(mut self, url_substring: &str, body: &str) -> Self {
        self.routes.push((
            url_substring.to_string(),
            200,
            "application/xml".to_string(),
            body.to_string(),
        ));
        self
    }

    pub fn with_status(mut self, url_substring: &str, status: u16) -> Self {
        self.routes.push((
            url_substring.to_string(),
            status,
            "text/plain".to_string(),
            String::new(),
        ));
        self
    }
}

#[async_trait]
impl Fetcher for MockFetcher {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse> {
        if let Ok(mut guard) = self.requests.lock() {
            guard.push(request.url.clone());
        }
        for (needle, status, content_type, body) in &self.routes {
            if request.url.contains(needle) {
                return Ok(FetchResponse {
                    url: request.url,
                    status: *status,
                    content_type: content_type.clone(),
                    charset: Some("utf-8".to_string()),
                    headers: Vec::new(),
                    body: Bytes::from(body.clone()),
                    title: None,
                    text: Some(body.clone()),
                    elapsed_ms: 1,
                });
            }
        }
        Err(BeastError::Transport(format!(
            "unmocked URL: {}",
            request.url
        )))
    }
}

pub struct MockSearchProvider {
    hits: Vec<SearchHit>,
}

impl MockSearchProvider {
    pub fn new(hits: Vec<SearchHit>) -> Self {
        Self { hits }
    }
}

#[async_trait]
impl SearchProvider for MockSearchProvider {
    fn name(&self) -> &'static str {
        "mock"
    }

    async fn search(&self, query: &str, limit: usize) -> Result<SearchResult> {
        Ok(SearchResult {
            query: query.to_string(),
            answers: Vec::new(),
            infoboxes: Vec::new(),
            hits: self.hits.iter().take(limit).cloned().collect(),
            unresponsive_engines: Vec::new(),
            elapsed_ms: 1,
        })
    }
}
