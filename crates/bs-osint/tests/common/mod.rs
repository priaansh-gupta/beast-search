#![forbid(unsafe_code)]

use std::collections::HashMap;

use async_trait::async_trait;
use bs_core::{BeastError, FetchRequest, FetchResponse, Fetcher};
use bytes::Bytes;

struct MockResponse {
    status: u16,
    final_url: String,
    headers: Vec<(String, String)>,
    body: String,
}

pub struct MockFetcher {
    responses: HashMap<String, MockResponse>,
}

impl MockFetcher {
    pub fn new() -> Self {
        Self {
            responses: HashMap::new(),
        }
    }

    pub fn insert(
        mut self,
        url: &str,
        status: u16,
        final_url: &str,
        headers: Vec<(&str, &str)>,
        body: &str,
    ) -> Self {
        self.responses.insert(
            url.to_owned(),
            MockResponse {
                status,
                final_url: final_url.to_owned(),
                headers: headers
                    .into_iter()
                    .map(|(k, v)| (k.to_owned(), v.to_owned()))
                    .collect(),
                body: body.to_owned(),
            },
        );
        self
    }
}

#[async_trait]
impl Fetcher for MockFetcher {
    async fn fetch(&self, request: FetchRequest) -> bs_core::Result<FetchResponse> {
        let Some(resp) = self.responses.get(&request.url) else {
            return Err(BeastError::HttpStatus(404));
        };
        Ok(FetchResponse {
            url: resp.final_url.clone(),
            status: resp.status,
            content_type: "text/html".to_owned(),
            charset: Some("utf-8".to_owned()),
            headers: resp.headers.clone(),
            body: Bytes::from(resp.body.clone().into_bytes()),
            title: None,
            text: None,
            elapsed_ms: 1,
        })
    }
}
