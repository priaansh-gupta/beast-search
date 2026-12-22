//! Pure-Rust SHA-256 Proof-of-Work fast-path for Hashcash-style HTML challenges.
//!
//! Detects `<script id="anubis_challenge" type="application/json">` payloads,
//! solves the leading-zero-nibble SHA-256 nonce directly via `sha2` with bounded
//! iterations, and builds the same-origin pass-challenge URL without starting QuickJS-NG.

use std::io::Write as _;

use bs_core::traits::{ChallengeOutcome, ChallengeRequest, HttpMethod};
use scraper::{Html, Selector};
use serde_json::Value;
use sha2::{Digest as _, Sha256};
use url::form_urlencoded;

use crate::runner::resolve_same_origin;

/// Default maximum nonce iterations for the native PoW solver.
pub const DEFAULT_MAX_POW_ITERATIONS: u64 = 5_000_000;

/// Maximum accepted leading-zero hex nibble difficulty (SHA-256 has 64 hex chars).
const MAX_SUPPORTED_DIFFICULTY: usize = 64;

/// Parsed Hashcash PoW challenge extracted from HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowChallenge {
    /// Challenge seed string hashed with the decimal nonce (`"{random_data}{nonce}"`).
    pub random_data: String,
    /// Required number of leading zero hex nibbles in the SHA-256 digest.
    pub difficulty: usize,
    /// Optional server-assigned challenge identifier.
    pub challenge_id: Option<String>,
    /// Algorithm name (e.g., `"fast"` or `"slow"`).
    pub algorithm: String,
    /// Optional base URL prefix from `<script id="anubis_base_prefix">`.
    pub base_prefix: String,
}

/// Solution returned by [`solve_pow_challenge`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowSolution {
    /// Winning decimal nonce.
    pub nonce: u64,
    /// Lowercase hex SHA-256 digest of `"{random_data}{nonce}"`.
    pub hash: String,
    /// Total candidate nonces tested (`nonce + 1` when starting from `0`).
    pub iterations: u64,
}

/// Detects and parses a Hashcash PoW JSON challenge block from `html`.
///
/// Looks for `<script id="anubis_challenge">` containing JSON with `randomData`
/// and `difficulty` (either nested under `challenge`/`rules` or top-level).
///
/// Returns `None` if no valid Hashcash challenge is found or the algorithm is
/// unsupported (such as `"metarefresh"`).
#[must_use]
pub fn parse_pow_challenge(html: &str) -> Option<PowChallenge> {
    if !html.contains("anubis_challenge") {
        return None;
    }

    let doc = Html::parse_document(html);
    let sel = Selector::parse("script#anubis_challenge").ok()?;
    let script_el = doc.select(&sel).next()?;
    let raw_json: String = script_el.text().collect();
    let value: Value = serde_json::from_str(raw_json.trim()).ok()?;

    let algorithm = value
        .pointer("/rules/algorithm")
        .or_else(|| value.pointer("/challenge/method"))
        .or_else(|| value.get("algorithm"))
        .or_else(|| value.get("method"))
        .and_then(Value::as_str)
        .unwrap_or("fast")
        .trim()
        .to_ascii_lowercase();

    if !matches!(algorithm.as_str(), "fast" | "slow") {
        return None;
    }

    let random_data = value
        .pointer("/challenge/randomData")
        .or_else(|| value.get("randomData"))
        .and_then(Value::as_str)?
        .to_string();

    if random_data.is_empty() {
        return None;
    }

    let difficulty_u64 = value
        .pointer("/rules/difficulty")
        .or_else(|| value.pointer("/challenge/difficulty"))
        .or_else(|| value.get("difficulty"))
        .and_then(Value::as_u64)?;

    let difficulty = usize::try_from(difficulty_u64).ok()?;
    if difficulty > MAX_SUPPORTED_DIFFICULTY {
        return None;
    }

    let challenge_id = value
        .pointer("/challenge/id")
        .or_else(|| value.get("id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let base_prefix = Selector::parse("script#anubis_base_prefix")
        .ok()
        .and_then(|s| doc.select(&s).next())
        .map(|el| el.text().collect::<String>())
        .and_then(|raw| serde_json::from_str::<String>(raw.trim()).ok())
        .map(|p| p.trim_end_matches('/').to_string())
        .unwrap_or_default();

    Some(PowChallenge {
        random_data,
        difficulty,
        challenge_id,
        algorithm,
        base_prefix,
    })
}

/// Checks whether a 32-byte SHA-256 digest has at least `difficulty` leading zero hex nibbles.
#[must_use]
pub fn has_leading_zero_nibbles(digest: &[u8; 32], difficulty: usize) -> bool {
    let full_bytes = difficulty / 2;
    if full_bytes > digest.len() {
        return false;
    }
    if digest[..full_bytes].iter().any(|&b| b != 0) {
        return false;
    }
    if difficulty % 2 == 1 {
        return full_bytes < digest.len() && (digest[full_bytes] >> 4) == 0;
    }
    true
}

/// Solves a Hashcash SHA-256 proof-of-work in pure safe Rust.
///
/// Finds the smallest `nonce` in `0..max_iterations` such that
/// `SHA-256("{random_data}{nonce}")` has at least `difficulty` leading zero
/// hex nibbles. Returns `None` if `difficulty > 64` or no solution is found
/// within `max_iterations`.
#[must_use]
pub fn solve_pow_challenge(
    random_data: &str,
    difficulty: usize,
    max_iterations: u64,
) -> Option<PowSolution> {
    if difficulty > MAX_SUPPORTED_DIFFICULTY || max_iterations == 0 {
        return None;
    }

    let mut base_hasher = Sha256::new();
    base_hasher.update(random_data.as_bytes());
    let mut nonce_buf = [0u8; 32];

    for nonce in 0..max_iterations {
        let mut cursor = &mut nonce_buf[..];
        if write!(cursor, "{nonce}").is_err() {
            return None;
        }
        let written = 32 - cursor.len();

        let mut hasher = base_hasher.clone();
        hasher.update(&nonce_buf[..written]);
        let digest_generic = hasher.finalize();
        let mut digest = [0u8; 32];
        digest.copy_from_slice(&digest_generic);

        if has_leading_zero_nibbles(&digest, difficulty) {
            return Some(PowSolution {
                nonce,
                hash: hex_lower(&digest),
                iterations: nonce + 1,
            });
        }
    }

    None
}

/// Attempts to solve a Hashcash PoW challenge without booting QuickJS-NG.
///
/// Uses [`DEFAULT_MAX_POW_ITERATIONS`] as the safety iteration cap.
#[must_use]
pub fn solve_pow_fast_path(request: &ChallengeRequest) -> Option<ChallengeOutcome> {
    solve_pow_fast_path_with_limit(request, DEFAULT_MAX_POW_ITERATIONS)
}

/// Attempts to solve a Hashcash PoW challenge with an explicit `max_iterations` bound.
#[must_use]
pub fn solve_pow_fast_path_with_limit(
    request: &ChallengeRequest,
    max_iterations: u64,
) -> Option<ChallengeOutcome> {
    let challenge = parse_pow_challenge(&request.html)?;
    let solution =
        solve_pow_challenge(&challenge.random_data, challenge.difficulty, max_iterations)?;

    let mut query = form_urlencoded::Serializer::new(String::new());
    if let Some(ref id) = challenge.challenge_id {
        query.append_pair("id", id);
    }
    query.append_pair("response", &solution.hash);
    query.append_pair("nonce", &solution.nonce.to_string());
    query.append_pair("redir", &request.url);
    query.append_pair("elapsedTime", "1");

    let target_rel = format!(
        "{}/.within.website/x/cmd/anubis/api/pass-challenge?{}",
        challenge.base_prefix,
        query.finish()
    );
    let resolved_url = resolve_same_origin(&request.url, &target_rel)?;

    Some(ChallengeOutcome {
        method: HttpMethod::Get,
        url: resolved_url,
        body: None,
        content_type: None,
        cookie: None,
    })
}

fn hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_pow_html(random_data: &str, difficulty: usize, id: &str) -> String {
        format!(
            r#"<!doctype html>
<html>
<head>
  <script id="anubis_challenge" type="application/json">
    {{"rules":{{"algorithm":"fast","difficulty":{difficulty},"report_as":{difficulty}}},"challenge":{{"id":"{id}","method":"fast","randomData":"{random_data}"}}}}
  </script>
</head>
<body></body>
</html>"#
        )
    }

    #[test]
    fn parses_standard_pow_challenge_html() {
        let html = sample_pow_html("deadbeef01", 3, "chal-42");
        let parsed = parse_pow_challenge(&html).expect("should parse PoW challenge");
        assert_eq!(parsed.random_data, "deadbeef01");
        assert_eq!(parsed.difficulty, 3);
        assert_eq!(parsed.challenge_id.as_deref(), Some("chal-42"));
        assert_eq!(parsed.algorithm, "fast");
        assert_eq!(parsed.base_prefix, "");
    }

    #[test]
    fn parses_flat_pow_json_and_base_prefix() {
        let html = r#"
        <script id="anubis_base_prefix" type="application/json">"/gate/"</script>
        <script id="anubis_challenge" type="application/json">
          {"randomData":"seed-xyz","difficulty":2}
        </script>"#;
        let parsed = parse_pow_challenge(html).expect("should parse flat payload");
        assert_eq!(parsed.random_data, "seed-xyz");
        assert_eq!(parsed.difficulty, 2);
        assert_eq!(parsed.challenge_id, None);
        assert_eq!(parsed.base_prefix, "/gate");
    }

    #[test]
    fn ignores_non_pow_or_metarefresh_html() {
        assert!(parse_pow_challenge("<html><body>hello</body></html>").is_none());
        let metarefresh = r#"
        <script id="anubis_challenge" type="application/json">
          {"rules":{"algorithm":"metarefresh","difficulty":1},"challenge":{"randomData":"abc"}}
        </script>"#;
        assert!(parse_pow_challenge(metarefresh).is_none());
    }

    #[test]
    fn solves_pow_and_verifies_sha256_digest() {
        let seed = "beast-search-pow-test";
        let difficulty = 3;
        let sol = solve_pow_challenge(seed, difficulty, 100_000).expect("solution found");

        let expected = Sha256::digest(format!("{seed}{}", sol.nonce).as_bytes());
        let expected_hex = hex_lower(&expected);
        assert_eq!(sol.hash, expected_hex);
        assert!(sol.hash.starts_with("000"));
        assert_eq!(sol.iterations, sol.nonce + 1);
    }

    #[test]
    fn respects_max_iterations_bound() {
        // Difficulty 16 (64 zero bits) cannot be solved in 32 iterations.
        assert!(solve_pow_challenge("unsolvable", 16, 32).is_none());
        assert!(solve_pow_challenge("zero-cap", 1, 0).is_none());
        assert!(solve_pow_challenge("too-hard", 65, 10).is_none());
    }

    #[test]
    fn fast_path_returns_same_origin_pass_challenge_outcome() {
        let html = sample_pow_html("fast-seed-123", 2, "id-7");
        let req = ChallengeRequest::new("https://docs.example/page?a=1", html);
        let outcome = solve_pow_fast_path(&req).expect("fast path should solve");
        assert_eq!(outcome.method, HttpMethod::Get);
        assert!(outcome.body.is_none());
        assert!(outcome.cookie.is_none());
        assert!(
            outcome.url.starts_with(
                "https://docs.example/.within.website/x/cmd/anubis/api/pass-challenge?"
            )
        );
        assert!(outcome.url.contains("id=id-7"));
        assert!(outcome.url.contains("response=00"));
        assert!(outcome.url.contains("nonce="));
    }

    #[tokio::test]
    async fn solver_uses_fast_path_without_js_script_logic() {
        use bs_core::traits::ChallengeSolver as _;

        let html = sample_pow_html("solver-seed", 2, "req-9");
        let req = ChallengeRequest::new("https://site.test/protected", html);
        let solver = crate::QuickJsChallengeSolver::new();
        let outcome = solver
            .solve(req)
            .await
            .expect("solve ok")
            .expect("outcome present");
        assert!(
            outcome
                .url
                .contains("/.within.website/x/cmd/anubis/api/pass-challenge?")
        );
        assert!(outcome.url.contains("response=00"));
    }
}
