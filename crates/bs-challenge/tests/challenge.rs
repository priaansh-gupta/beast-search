//! Integration tests for `bs-challenge` (`CP-3.1..3.3`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use async_trait::async_trait;
use bs_challenge::crypto::digest_bytes;
use bs_challenge::runner::{normalize_multipart_form_data, parse_cookie_header};
use bs_challenge::{QuickJsChallengeSolver, ROUNDS, replay_challenge_rounds};
use bs_core::error::{BeastError, Result};
use bs_core::traits::{
    ChallengeRequest, ChallengeSolver, FetchRequest, FetchResponse, Fetcher, HttpMethod,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct BotCheckExpected {
    method: String,
    url: String,
    cookie: String,
}

#[derive(Deserialize)]
struct BotCheckFixture {
    url: String,
    html: String,
    expected: BotCheckExpected,
}

#[derive(Deserialize)]
struct VmEscapeFixture {
    url: String,
    html: String,
    expected_url_prefix: String,
}

#[derive(Deserialize)]
struct ChallengeCasesFixture {
    bot_check: BotCheckFixture,
    oom_scripts: Vec<String>,
    infinite_loop_script: String,
    vm_escape_probe: VmEscapeFixture,
}

fn load_fixture() -> ChallengeCasesFixture {
    let raw = include_str!("../../../testdata/challenge_cases.json");
    serde_json::from_str(raw).expect("valid testdata/challenge_cases.json")
}

#[tokio::test]
async fn solves_bot_check_fixture() {
    let fixture = load_fixture();
    let solver = QuickJsChallengeSolver::new();
    let req = ChallengeRequest::new(fixture.bot_check.url, fixture.bot_check.html);

    let outcome = solver
        .solve(req)
        .await
        .expect("sandbox should succeed")
        .expect("bot_check must trigger navigation");

    assert_eq!(outcome.method.as_str(), fixture.bot_check.expected.method);
    assert_eq!(outcome.url, fixture.bot_check.expected.url);
    assert_eq!(
        outcome.cookie.as_deref(),
        Some(fixture.bot_check.expected.cookie.as_str())
    );
}

#[tokio::test]
async fn aborts_array_and_typed_array_oom_scripts() {
    let fixture = load_fixture();
    let solver = QuickJsChallengeSolver::new();

    assert_eq!(fixture.oom_scripts.len(), 2);
    for (idx, html) in fixture.oom_scripts.iter().enumerate() {
        let mut req = ChallengeRequest::new("https://site.test/oom", html);
        req.timeout_ms = 5_000;
        req.memory_limit_bytes = 16 * 1024 * 1024;
        let err = solver
            .solve(req)
            .await
            .expect_err(&format!("OOM script #{idx} must fail"));
        assert!(
            matches!(err, BeastError::ChallengeFailed(_)),
            "expected ChallengeFailed for OOM #{idx}, got {err:?}"
        );
    }
}

#[tokio::test]
async fn aborts_infinite_loop_on_timeout() {
    let fixture = load_fixture();
    let solver = QuickJsChallengeSolver::new();

    let mut req = ChallengeRequest::new("https://site.test/loop", fixture.infinite_loop_script);
    req.timeout_ms = 200;
    let started = Instant::now();
    let err = solver
        .solve(req)
        .await
        .expect_err("infinite loop must abort on interrupt");
    let elapsed = started.elapsed();

    assert!(matches!(err, BeastError::ChallengeFailed(_)));
    assert!(
        elapsed.as_millis() < 2_000,
        "interrupt handler took too long: {elapsed:?}"
    );
}

#[tokio::test]
async fn blocks_vm_escape_probe_fs_and_network() {
    let fixture = load_fixture();
    let solver = QuickJsChallengeSolver::new();

    let req = ChallengeRequest::new(fixture.vm_escape_probe.url, fixture.vm_escape_probe.html);
    let outcome = solver
        .solve(req)
        .await
        .expect("probe must finish cleanly")
        .expect("probe triggers location.href");

    assert!(
        outcome
            .url
            .starts_with(&fixture.vm_escape_probe.expected_url_prefix),
        "unexpected URL: {}",
        outcome.url
    );
    assert!(!outcome.url.contains("read"));
    assert!(!outcome.url.contains("fetched"));
    assert!(outcome.url.contains("TypeError"));
    assert!(outcome.url.contains("NotCapable"));
}

#[tokio::test]
async fn solves_offline_pow_sha256_under_100ms() {
    let html = r#"<!doctype html>
<html>
<head><title>Making sure you're not a bot!</title></head>
<body>
<script id="anubis_challenge" type="application/json">{"challenge":"beast-anubis-seed-2026","difficulty":2}</script>
<script>
document.addEventListener("DOMContentLoaded", async () => {
  const cfg = JSON.parse(document.getElementById("anubis_challenge").textContent);
  const enc = new TextEncoder();
  const prefix = "0".repeat(cfg.difficulty);
  for (let nonce = 0; nonce < 20000; nonce++) {
    const buf = await crypto.subtle.digest("SHA-256", enc.encode(cfg.challenge + ":" + nonce));
    const bytes = new Uint8Array(buf);
    let hex = "";
    for (let i = 0; i < 4; i++) {
      hex += bytes[i].toString(16).padStart(2, "0");
    }
    if (hex.startsWith(prefix)) {
      document.cookie = "techaro.lol-anubis-auth=ok-" + nonce + "; path=/; max-age=3600";
      location.replace("/.within.website/x/cmd/anubis/api/pass-challenge?nonce=" + nonce + "&response=" + hex);
      break;
    }
  }
});
</script>
</body>
</html>"#;

    let solver = QuickJsChallengeSolver::new();
    // Warm up allocator/CPU once if needed, then measure the solve itself.
    let started = Instant::now();
    let outcome = solver
        .solve(ChallengeRequest::new("https://anubis.test/page", html))
        .await
        .expect("PoW solve must succeed")
        .expect("PoW solve must navigate");
    let elapsed = started.elapsed();

    assert_eq!(outcome.method, HttpMethod::Get);
    assert!(
        outcome.url.starts_with(
            "https://anubis.test/.within.website/x/cmd/anubis/api/pass-challenge?nonce="
        )
    );
    assert!(
        outcome
            .cookie
            .as_deref()
            .is_some_and(|c| c.starts_with("techaro.lol-anubis-auth=ok-"))
    );
    // Keep strict 100 ms budget in release builds; allow headroom for debug/CI runner contention.
    let budget_ms: u128 = if cfg!(debug_assertions) { 1_000 } else { 100 };
    assert!(
        elapsed.as_millis() < budget_ms,
        "PoW solve exceeded {budget_ms} ms budget: {elapsed:?}"
    );
    eprintln!("SHA-256 PoW solved in {elapsed:?}");
}

#[tokio::test]
async fn form_method_normalization_and_post_multipart_urlencoded() {
    let html = r#"
<form method="DIALOG" action="/ignored"></form>
<form method="BOGUS" action="/default"></form>
<form method="POST" enctype="multipart/form-data" action="/submit">
  <input type="text" name="user" value="alice & bob">
  <input type="hidden" name="token" value="xyz">
</form>
<script>
  const forms = document.forms;
  if (forms[0].method !== "dialog") throw new Error("expected dialog");
  if (forms[1].method !== "get") throw new Error("expected get");
  if (forms[2].method !== "post") throw new Error("expected post");
  forms[2].submit();
</script>"#;

    let solver = QuickJsChallengeSolver::new();
    let outcome = solver
        .solve(ChallengeRequest::new("https://site.test/form", html))
        .await
        .unwrap()
        .expect("form submit must navigate");

    assert_eq!(outcome.method, HttpMethod::Post);
    assert_eq!(outcome.url, "https://site.test/submit");
    assert_eq!(
        outcome.content_type.as_deref(),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(
        outcome.body.as_deref(),
        Some("user=alice+%26+bob&token=xyz")
    );
}

#[tokio::test]
async fn enforces_same_origin_and_supports_browser_shims() {
    let solver = QuickJsChallengeSolver::new();

    // Cross-origin navigation must be suppressed (Ok(None)).
    let cross = solver
        .solve(ChallengeRequest::new(
            "https://site.test/a",
            r#"<script>location.href = "https://other.example/steal";</script>"#,
        ))
        .await
        .unwrap();
    assert!(cross.is_none());

    // Browser shims: history.replaceState, URL/URLSearchParams, atob/btoa, SHA-512,
    // getRandomValues, canvas, matchMedia, Intl, performance.now, bounded setTimeout.
    let shim_html = r##"
<div id="box" class="card active" data-seed="aGVsbG8="></div>
<canvas id="c"></canvas>
<script>
  history.replaceState({ step: 1 }, "", "/checked");
  const u = new URL("/next", location.href);
  u.searchParams.set("decoded", atob(document.querySelector("#box.card").dataset.seed));
  u.searchParams.set("reencoded", btoa("ok"));
  const rng = crypto.getRandomValues(new Uint8Array(8));
  if (rng.length !== 8) throw new Error("rng");
  const ctx2d = document.getElementById("c").getContext("2d");
  ctx2d.fillRect(0, 0, 10, 10);
  const mm = matchMedia("(prefers-color-scheme: dark)");
  const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
  const t0 = performance.now();
  setTimeout(async () => {
    const hash = await crypto.subtle.digest("SHA-512", new TextEncoder().encode("abc"));
    const firstByte = new Uint8Array(hash)[0];
    u.searchParams.set("h", String(firstByte));
    u.searchParams.set("tz", tz);
    u.searchParams.set("mm", String(mm.matches));
    u.searchParams.set("dt", String(performance.now() >= t0));
    location.assign(u.href);
  }, 25);
</script>"##;

    let outcome = solver
        .solve(ChallengeRequest::new("https://site.test/start", shim_html))
        .await
        .unwrap()
        .expect("shim script must navigate");

    let expected_sha512 = digest_bytes("SHA-512", b"abc").unwrap();
    assert_eq!(outcome.method, HttpMethod::Get);
    assert!(outcome.url.contains("decoded=hello"));
    assert!(outcome.url.contains("reencoded=b2s%3D"));
    assert!(outcome.url.contains(&format!("h={}", expected_sha512[0])));
    assert!(outcome.url.contains("tz=UTC"));
    assert!(outcome.url.contains("mm=false"));
    assert!(outcome.url.contains("dt=true"));
}

struct MockChallengeFetcher {
    requests: Arc<Mutex<Vec<FetchRequest>>>,
    fixture: BotCheckFixture,
}

#[async_trait]
impl Fetcher for MockChallengeFetcher {
    async fn fetch(&self, request: FetchRequest) -> Result<FetchResponse> {
        self.requests.lock().unwrap().push(request.clone());
        let has_cookie = request
            .cookies
            .iter()
            .any(|(k, v)| k == "passed" && v == "1");
        let passed = request.url == "https://site.test/checked?solution=abab" && has_cookie;

        let body = if passed {
            b"<p>Welcome</p>".to_vec()
        } else if request.url.contains("round1") {
            b"<script>document.cookie='stage=1'; location.href='/checked';</script>".to_vec()
        } else {
            self.fixture.html.as_bytes().to_vec()
        };

        Ok(FetchResponse {
            url: request.url,
            status: 200,
            content_type: "text/html".to_string(),
            charset: Some("utf-8".to_string()),
            headers: vec![],
            body: body.into(),
            title: None,
            text: None,
            elapsed_ms: 1,
        })
    }
}

#[tokio::test]
async fn replays_challenge_rounds_preserving_original_url() {
    assert_eq!(ROUNDS, 2);
    let fixture = load_fixture();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let fetcher = MockChallengeFetcher {
        requests: Arc::clone(&seen),
        fixture: fixture.bot_check,
    };
    let solver = QuickJsChallengeSolver::new();

    let resp = replay_challenge_rounds(
        &fetcher,
        &solver,
        FetchRequest::get("https://site.test/round1"),
    )
    .await
    .expect("2-round replay succeeds");

    assert_eq!(resp.url, "https://site.test/round1");
    assert_eq!(resp.body.as_ref(), b"<p>Welcome</p>");
    let log = seen.lock().unwrap();
    assert_eq!(log.len(), 3);
    assert_eq!(log[0].url, "https://site.test/round1");
    assert_eq!(log[1].url, "https://site.test/checked");
    assert_eq!(log[2].url, "https://site.test/checked?solution=abab");
    let cookie_map: HashMap<_, _> = log[2].cookies.iter().cloned().collect();
    assert_eq!(cookie_map.get("stage").map(String::as_str), Some("1"));
    assert_eq!(cookie_map.get("passed").map(String::as_str), Some("1"));
}

#[test]
fn multipart_and_cookie_helpers_work() {
    let raw = "--b123\r\nContent-Disposition: form-data; name=\"a\"\r\n\r\n1 2\r\n--b123\r\nContent-Disposition: form-data; name=\"b\"\r\n\r\nx=y\r\n--b123--\r\n";
    let (ct, body) =
        normalize_multipart_form_data(Some("multipart/form-data; boundary=b123"), Some(raw));
    assert_eq!(ct.as_deref(), Some("application/x-www-form-urlencoded"));
    assert_eq!(body.as_deref(), Some("a=1+2&b=x%3Dy"));

    let cookies = parse_cookie_header("a=1; b=two=2; ");
    assert_eq!(
        cookies,
        vec![
            ("a".to_string(), "1".to_string()),
            ("b".to_string(), "two=2".to_string()),
        ]
    );
}

#[tokio::test]
async fn resists_hook_tampering_zero_memory_limit_and_oversized_digest() {
    let solver = QuickJsChallengeSolver::new();

    // Untrusted script deletes/replaces __beast_* bridge hooks; captured handles remain intact.
    let tamper_html = r#"<script>
      globalThis.__beast_take_outcome = () => JSON.stringify({ method: "POST", url: "https://site.test/spoof" });
      globalThis.__beast_has_navigated = () => { throw new Error("tampered"); };
      location.href = "https://site.test/real";
    </script>"#;
    let mut req = ChallengeRequest::new("https://site.test/start", tamper_html);
    req.memory_limit_bytes = 0; // Must clamp to 16 MiB, never disable the cap!
    let outcome = solver
        .solve(req)
        .await
        .expect("captured handles ignore hook tampering")
        .expect("real navigation preserved");
    assert_eq!(outcome.method, HttpMethod::Get);
    assert_eq!(outcome.url, "https://site.test/real");

    // Hostile fake buffer claiming length 8 MiB must fail cleanly inside QuickJS cap.
    let big_digest_html = r#"<script>
      (async () => {
        try {
          await crypto.subtle.digest("SHA-256", new Uint8Array(2 * 1024 * 1024));
          location.href = "https://site.test/unexpected";
        } catch (e) {
          location.href = "https://site.test/capped";
        }
      })();
    </script>"#;
    let capped = solver
        .solve(ChallengeRequest::new(
            "https://site.test/start",
            big_digest_html,
        ))
        .await
        .expect("capped digest handles error")
        .expect("navigates to capped");
    assert_eq!(capped.url, "https://site.test/capped");

    // memory_limit_bytes == 0 must clamp to 16 MiB and still abort a 24 MiB allocation.
    let mut oom_req = ChallengeRequest::new(
        "https://site.test/oom0",
        "<script>new Uint8Array(24 * 1024 * 1024);</script>",
    );
    oom_req.memory_limit_bytes = 0;
    assert!(matches!(
        solver.solve(oom_req).await,
        Err(BeastError::ChallengeFailed(_))
    ));
}
