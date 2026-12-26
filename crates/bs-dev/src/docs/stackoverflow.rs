//! Zero-key Stack Exchange API v2.3 Q&A lookup (`bs docs --stackoverflow <query>`).

use bs_core::{
    BeastError, Result,
    traits::{FetchRequest, Fetcher, HttpMethod},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Base endpoint for Stack Exchange API v2.3.
pub const STACKEXCHANGE_API_BASE: &str = "https://api.stackexchange.com/2.3";

/// A single Stack Overflow answer (accepted answers prioritized).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackAnswer {
    pub answer_id: u64,
    pub score: i64,
    pub is_accepted: bool,
    pub body_text: String,
}

/// A Stack Overflow question with optional accepted/top answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackQuestion {
    pub question_id: u64,
    pub title: String,
    pub link: String,
    pub score: i64,
    pub answer_count: u64,
    pub is_answered: bool,
    pub tags: Vec<String>,
    pub accepted_answer: Option<StackAnswer>,
}

/// Result returned by [`search_stackoverflow`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackOverflowResult {
    pub query: String,
    pub tag: Option<String>,
    pub questions: Vec<StackQuestion>,
}

/// Searches Stack Overflow via the zero-key Stack Exchange API v2.3 and fetches
/// accepted answers for returned questions.
pub async fn search_stackoverflow(
    fetcher: &dyn Fetcher,
    query: &str,
    tag: Option<&str>,
    limit: usize,
) -> Result<StackOverflowResult> {
    let q = query.trim();
    if q.is_empty() {
        return Err(BeastError::SearchEmptyQuery);
    }
    let page_size = limit.clamp(1, 20);
    let q_enc: String = url::form_urlencoded::byte_serialize(q.as_bytes()).collect();
    let mut search_url = format!(
        "{STACKEXCHANGE_API_BASE}/search/advanced?order=desc&sort=relevance&site=stackoverflow&pagesize={page_size}&q={q_enc}"
    );
    if let Some(t) = tag.map(str::trim).filter(|s| !s.is_empty()) {
        let t_enc: String = url::form_urlencoded::byte_serialize(t.as_bytes()).collect();
        search_url.push_str(&format!("&tagged={t_enc}"));
    }

    let req = FetchRequest {
        url: search_url,
        method: HttpMethod::Get,
        allow_fallbacks: false,
        solve_challenges: false,
        max_bytes: 2 * 1024 * 1024,
        headers: vec![
            ("Accept".to_string(), "application/json".to_string()),
            ("User-Agent".to_string(), bs_core::USER_AGENT.to_string()),
        ],
        ..Default::default()
    };

    let resp = fetcher.fetch(req).await?;
    if resp.status >= 400 {
        return Err(BeastError::HttpStatus(resp.status));
    }

    let json: Value = serde_json::from_slice(&resp.body)
        .map_err(|e| BeastError::ExtractionFailed(format!("invalid Stack Exchange JSON: {e}")))?;

    let mut questions = parse_questions(&json);
    let ids: Vec<String> = questions
        .iter()
        .filter(|q| q.is_answered)
        .map(|q| q.question_id.to_string())
        .take(10)
        .collect();

    if !ids.is_empty() {
        let answers_url = format!(
            "{STACKEXCHANGE_API_BASE}/questions/{}/answers?order=desc&sort=votes&site=stackoverflow&filter=withbody&pagesize=30",
            ids.join(";")
        );
        let a_req = FetchRequest {
            url: answers_url,
            method: HttpMethod::Get,
            allow_fallbacks: false,
            solve_challenges: false,
            max_bytes: 4 * 1024 * 1024,
            headers: vec![
                ("Accept".to_string(), "application/json".to_string()),
                ("User-Agent".to_string(), bs_core::USER_AGENT.to_string()),
            ],
            ..Default::default()
        };
        if let Ok(a_resp) = fetcher.fetch(a_req).await
            && (200..300).contains(&a_resp.status)
            && let Ok(a_json) = serde_json::from_slice::<Value>(&a_resp.body)
        {
            attach_best_answers(&mut questions, &a_json);
        }
    }

    Ok(StackOverflowResult {
        query: q.to_string(),
        tag: tag.map(str::to_string),
        questions,
    })
}

fn parse_questions(json: &Value) -> Vec<StackQuestion> {
    json["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let question_id = item["question_id"].as_u64()?;
                    let title = decode_html_entities(item["title"].as_str().unwrap_or(""));
                    let link = item["link"].as_str().unwrap_or("").to_string();
                    let score = item["score"].as_i64().unwrap_or(0);
                    let answer_count = item["answer_count"].as_u64().unwrap_or(0);
                    let is_answered = item["is_answered"].as_bool().unwrap_or(false);
                    let tags = item["tags"]
                        .as_array()
                        .map(|t| {
                            t.iter()
                                .filter_map(Value::as_str)
                                .map(ToString::to_string)
                                .collect()
                        })
                        .unwrap_or_default();
                    Some(StackQuestion {
                        question_id,
                        title,
                        link,
                        score,
                        answer_count,
                        is_answered,
                        tags,
                        accepted_answer: None,
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn attach_best_answers(questions: &mut [StackQuestion], json: &Value) {
    let Some(items) = json["items"].as_array() else {
        return;
    };
    for q in questions.iter_mut() {
        let mut best: Option<StackAnswer> = None;
        for item in items {
            if item["question_id"].as_u64() != Some(q.question_id) {
                continue;
            }
            let cand = StackAnswer {
                answer_id: item["answer_id"].as_u64().unwrap_or(0),
                score: item["score"].as_i64().unwrap_or(0),
                is_accepted: item["is_accepted"].as_bool().unwrap_or(false),
                body_text: strip_html_tags(item["body"].as_str().unwrap_or("")),
            };
            let replace = match &best {
                None => true,
                Some(cur) => {
                    (cand.is_accepted && !cur.is_accepted)
                        || (cand.is_accepted == cur.is_accepted && cand.score > cur.score)
                }
            };
            if replace {
                best = Some(cand);
            }
        }
        q.accepted_answer = best;
    }
}

fn strip_html_tags(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    decode_html_entities(&out).trim().to_string()
}

fn decode_html_entities(input: &str) -> String {
    input
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use bs_core::traits::FetchResponse;
    use bytes::Bytes;

    struct SoMock;
    #[async_trait]
    impl Fetcher for SoMock {
        async fn fetch(&self, req: FetchRequest) -> Result<FetchResponse> {
            let body = if req.url.contains("/search/advanced") {
                r#"{"items":[{"question_id":42,"title":"How to use tokio::select! &amp; cancel","link":"https://stackoverflow.com/q/42","score":120,"answer_count":2,"is_answered":true,"tags":["rust","tokio"]}]}"#
            } else {
                r#"{"items":[{"question_id":42,"answer_id":99,"score":200,"is_accepted":true,"body":"<p>Use <code>tokio::select!</code> with a cancellation token.</p>"}]}"#
            };
            Ok(FetchResponse {
                url: req.url,
                status: 200,
                content_type: "application/json".to_string(),
                charset: Some("utf-8".to_string()),
                headers: Vec::new(),
                body: Bytes::from_static(body.as_bytes()),
                title: None,
                text: None,
                elapsed_ms: 1,
            })
        }
    }

    #[tokio::test]
    async fn searches_stackoverflow_and_attaches_accepted_answer() {
        let res = search_stackoverflow(&SoMock, "tokio select", Some("rust"), 5)
            .await
            .unwrap();
        assert_eq!(res.questions.len(), 1);
        assert_eq!(res.questions[0].title, "How to use tokio::select! & cancel");
        let ans = res.questions[0].accepted_answer.as_ref().unwrap();
        assert!(ans.is_accepted);
        assert!(ans.body_text.contains("cancellation token"));
    }
}
