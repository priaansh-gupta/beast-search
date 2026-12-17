#![forbid(unsafe_code)]
//! Singleflight request coalescing over [`tokio::sync::watch`].

use std::{collections::HashMap, future::Future, io, sync::Arc};

use tokio::sync::{Mutex, watch};

use crate::{
    error::{BeastError, Result},
    traits::{FetchRequest, FetchResponse, HttpMethod, ImpersonateProfile},
};

/// Canonical key identifying coalescible idempotent fetches.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CoalesceKey {
    /// Request method token (`"GET"` or `"HEAD"`).
    pub method: &'static str,
    /// Target URL string.
    pub url: String,
    /// Browser impersonation profile tag.
    pub impersonate_tag: u8,
    /// Stealth header toggle.
    pub stealthy_headers: bool,
    /// Fallback agent toggle.
    pub allow_fallbacks: bool,
    /// Challenge solver toggle.
    pub solve_challenges: bool,
    /// Maximum redirect hops.
    pub max_redirects: usize,
    /// Maximum response bytes.
    pub max_bytes: usize,
    /// Explicit proxy URL, if any.
    pub proxy: Option<String>,
    /// Markdown content-negotiation toggle.
    pub negotiate_markdown: bool,
    /// Binary payload opt-in toggle.
    pub allow_binary: bool,
}

const fn profile_tag(profile: ImpersonateProfile) -> u8 {
    match profile {
        ImpersonateProfile::Safari => 0,
        ImpersonateProfile::Chrome => 1,
        ImpersonateProfile::Firefox => 2,
        ImpersonateProfile::Edge => 3,
        ImpersonateProfile::Random => 4,
        ImpersonateProfile::None => 5,
    }
}

impl CoalesceKey {
    /// Derives a [`CoalesceKey`] when `req` is safe to coalesce across concurrent callers.
    ///
    /// Non-idempotent methods or requests with custom headers, cookies, or bodies
    /// return `None` so side effects and per-caller credentials are never shared.
    #[must_use]
    pub fn from_request(req: &FetchRequest) -> Option<Self> {
        if !matches!(req.method, HttpMethod::Get | HttpMethod::Head) {
            return None;
        }
        if req.body.is_some() || !req.headers.is_empty() || !req.cookies.is_empty() {
            return None;
        }
        Some(Self {
            method: req.method.as_str(),
            url: req.url.clone(),
            impersonate_tag: profile_tag(req.impersonate),
            stealthy_headers: req.stealthy_headers,
            allow_fallbacks: req.allow_fallbacks,
            solve_challenges: req.solve_challenges,
            max_redirects: req.max_redirects,
            max_bytes: req.max_bytes,
            proxy: req.proxy.clone(),
            negotiate_markdown: req.negotiate_markdown,
            allow_binary: req.allow_binary,
        })
    }
}

type SharedOutcome = Arc<Result<FetchResponse>>;
type InFlightMap = HashMap<CoalesceKey, watch::Receiver<Option<SharedOutcome>>>;

/// Deduplicates concurrent identical fetches so only one origin request executes.
///
/// # Examples
///
/// ```
/// use bs_core::coalesce::{CoalesceKey, Coalescer};
/// use bs_core::FetchRequest;
///
/// let coalescer = Coalescer::new();
/// let req = FetchRequest::get("https://example.com/");
/// assert!(CoalesceKey::from_request(&req).is_some());
/// drop(coalescer);
/// ```
#[derive(Debug, Default)]
pub struct Coalescer {
    in_flight: Mutex<InFlightMap>,
}

impl Coalescer {
    /// Creates an empty singleflight [`Coalescer`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            in_flight: Mutex::new(HashMap::new()),
        }
    }

    /// Executes `work` once for all concurrent callers sharing `key`, broadcasting
    /// the resulting [`FetchResponse`] or error via [`tokio::sync::watch`].
    ///
    /// # Errors
    ///
    /// Propagates the leader's [`BeastError`] to all coalesced callers.
    pub async fn run<F, Fut>(&self, key: CoalesceKey, work: F) -> Result<FetchResponse>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<FetchResponse>>,
    {
        let (tx, mut rx, is_leader) = {
            let mut guard = self.in_flight.lock().await;
            if let Some(existing_rx) = guard.get(&key) {
                (None, existing_rx.clone(), false)
            } else {
                let (tx, rx) = watch::channel(None);
                guard.insert(key.clone(), rx.clone());
                (Some(tx), rx, true)
            }
        };

        if !is_leader {
            return wait_for_outcome(&mut rx).await;
        }

        let tx = tx.expect("leader always holds watch sender");
        let mut guard = InFlightGuard {
            in_flight: &self.in_flight,
            key: Some(key),
            tx: Some(tx),
        };

        let result = work().await;
        let shared: SharedOutcome = Arc::new(result);
        guard.complete(Arc::clone(&shared)).await;
        unpack_outcome(&shared)
    }
}

async fn wait_for_outcome(
    rx: &mut watch::Receiver<Option<SharedOutcome>>,
) -> Result<FetchResponse> {
    loop {
        if let Some(shared) = rx.borrow_and_update().as_ref() {
            return unpack_outcome(shared);
        }
        if rx.changed().await.is_err() {
            return Err(BeastError::Transport(
                "coalesced in-flight request was cancelled".to_string(),
            ));
        }
    }
}

fn unpack_outcome(shared: &SharedOutcome) -> Result<FetchResponse> {
    match shared.as_ref() {
        Ok(resp) => Ok(resp.clone()),
        Err(err) => Err(clone_beast_error(err)),
    }
}

fn clone_beast_error(err: &BeastError) -> BeastError {
    match err {
        BeastError::InvalidUrl(v) => BeastError::InvalidUrl(v.clone()),
        BeastError::DnsResolutionFailed { host, reason } => BeastError::DnsResolutionFailed {
            host: host.clone(),
            reason: reason.clone(),
        },
        BeastError::NonPublicAddress(v) => BeastError::NonPublicAddress(v.clone()),
        BeastError::TooManyRedirects => BeastError::TooManyRedirects,
        BeastError::Blocked { status, reason } => BeastError::Blocked {
            status: *status,
            reason: reason.clone(),
        },
        BeastError::HttpStatus(code) => BeastError::HttpStatus(*code),
        BeastError::UnsupportedMediaType(v) => BeastError::UnsupportedMediaType(v.clone()),
        BeastError::Transport(v) => BeastError::Transport(v.clone()),
        BeastError::Timeout => BeastError::Timeout,
        BeastError::ChallengeFailed(v) => BeastError::ChallengeFailed(v.clone()),
        BeastError::ExtractionFailed(v) => BeastError::ExtractionFailed(v.clone()),
        BeastError::SearchEmptyQuery => BeastError::SearchEmptyQuery,
        BeastError::SearchBangUnsupported => BeastError::SearchBangUnsupported,
        BeastError::SearchFailed(v) => BeastError::SearchFailed(v.clone()),
        BeastError::Config(v) => BeastError::Config(v.clone()),
        BeastError::Io(io_err) => BeastError::Io(io::Error::new(io_err.kind(), io_err.to_string())),
    }
}

struct InFlightGuard<'a> {
    in_flight: &'a Mutex<InFlightMap>,
    key: Option<CoalesceKey>,
    tx: Option<watch::Sender<Option<SharedOutcome>>>,
}

impl InFlightGuard<'_> {
    async fn complete(&mut self, outcome: SharedOutcome) {
        if let Some(key) = self.key.take() {
            let mut guard = self.in_flight.lock().await;
            guard.remove(&key);
        }
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Some(outcome));
        }
    }
}

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        if let Some(key) = self.key.take()
            && let Ok(mut guard) = self.in_flight.try_lock()
        {
            guard.remove(&key);
        }
        if let Some(tx) = self.tx.take() {
            let cancelled = Arc::new(Err(BeastError::Transport(
                "coalesced in-flight request was dropped".to_string(),
            )));
            let _ = tx.send(Some(cancelled));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use bytes::Bytes;

    use super::*;

    fn sample_response(url: &str) -> FetchResponse {
        FetchResponse {
            url: url.to_string(),
            status: 200,
            content_type: "text/html".to_string(),
            charset: Some("utf-8".to_string()),
            headers: Vec::new(),
            body: Bytes::from_static(b"ok"),
            title: Some("Title".to_string()),
            text: Some("ok".to_string()),
            elapsed_ms: 1,
        }
    }

    #[tokio::test]
    async fn coalesces_concurrent_identical_requests() {
        let coalescer = Arc::new(Coalescer::new());
        let calls = Arc::new(AtomicUsize::new(0));
        let key = CoalesceKey::from_request(&FetchRequest::get("https://example.com/a")).unwrap();

        let c1 = Arc::clone(&coalescer);
        let k1 = key.clone();
        let n1 = Arc::clone(&calls);
        let h1 = tokio::spawn(async move {
            c1.run(k1, || async move {
                n1.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(std::time::Duration::from_millis(30)).await;
                Ok(sample_response("https://example.com/a"))
            })
            .await
        });

        let c2 = Arc::clone(&coalescer);
        let k2 = key.clone();
        let n2 = Arc::clone(&calls);
        let h2 = tokio::spawn(async move {
            c2.run(k2, || async move {
                n2.fetch_add(1, Ordering::SeqCst);
                Ok(sample_response("https://example.com/a"))
            })
            .await
        });

        let (r1, r2) = tokio::join!(h1, h2);
        assert_eq!(r1.unwrap().unwrap().url, "https://example.com/a");
        assert_eq!(r2.unwrap().unwrap().url, "https://example.com/a");
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // Subsequent call after completion runs a fresh execution.
        let r3 = coalescer
            .run(key, || async {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(sample_response("https://example.com/a"))
            })
            .await
            .unwrap();
        assert_eq!(r3.status, 200);
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn coalesce_key_distinguishes_negotiate_markdown() {
        let req_plain = FetchRequest::get("https://example.com/");
        let mut req_md = FetchRequest::get("https://example.com/");
        req_md.negotiate_markdown = true;
        assert_ne!(
            CoalesceKey::from_request(&req_plain),
            CoalesceKey::from_request(&req_md)
        );
    }
}
