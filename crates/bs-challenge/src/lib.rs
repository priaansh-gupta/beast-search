#![forbid(unsafe_code)]
//! Sandboxed QuickJS-NG bot-challenge solver for Beast Search.
//!
//! Evaluates untrusted inline challenge `<script>` blocks offline with zero
//! network, filesystem, or process globals, enforces strict memory (`16 MiB`
//! default) and execution-time (`5 s` default) bounds, provides a minimal DOM
//! with a native `sha2` WebCrypto shim, and replays up to [`ROUNDS`] challenge
//! hops over any [`bs_core::Fetcher`].
//!
//! # Example
//!
//! ```
//! # tokio::runtime::Runtime::new().unwrap().block_on(async {
//! use bs_challenge::QuickJsChallengeSolver;
//! use bs_core::traits::{ChallengeRequest, ChallengeSolver, HttpMethod};
//!
//! let solver = QuickJsChallengeSolver::new();
//! let req = ChallengeRequest::new(
//!     "https://site.test/check",
//!     r#"<form method="GET" action="/ok"><input type="hidden" name="k" value="v"></form>
//!        <script>document.forms[0].requestSubmit();</script>"#,
//! );
//! let outcome = solver.solve(req).await.unwrap().expect("navigation");
//! assert_eq!(outcome.method, HttpMethod::Get);
//! assert_eq!(outcome.url, "https://site.test/ok?k=v");
//! # });
//! ```

pub mod crypto;
pub mod detect;
pub mod dom;
pub mod pow_challenge;
pub mod runner;
pub mod sandbox;

pub use detect::{
    FingerprintKind, FingerprintMatch, FingerprintSource, detect_fingerprints,
    detect_html_fingerprints, has_pow_widget,
};
pub use pow_challenge::{
    DEFAULT_MAX_POW_ITERATIONS, PowChallenge, PowSolution, parse_pow_challenge,
    solve_pow_challenge, solve_pow_fast_path,
};
pub use runner::{ROUNDS, replay_challenge_rounds};
pub use sandbox::{MAX_CONCURRENT_SANDBOXES, QuickJsChallengeSolver};
