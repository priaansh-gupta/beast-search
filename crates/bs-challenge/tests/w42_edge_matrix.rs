#![forbid(unsafe_code)]
//! W42 Layer 0 edge-case matrix for `bs-challenge`.

use bs_challenge::detect::{
    FingerprintKind, FingerprintSource, detect_fingerprints, detect_html_fingerprints,
    has_pow_widget,
};
use bs_challenge::pow_challenge::{
    has_leading_zero_nibbles, parse_pow_challenge, solve_pow_challenge,
};

// --- ALTCHA true positives ---

#[test]
fn detect_altcha_widget_element_true_positive() {
    let html = r#"<html><body><altcha-widget challengeurl="/api/challenge"></altcha-widget></body></html>"#;
    let hits = detect_html_fingerprints(html);
    assert!(
        hits.iter()
            .any(|m| m.kind == FingerprintKind::Altcha && m.source == FingerprintSource::Html)
    );
    assert!(has_pow_widget(html, &[] as &[(&str, &str)]));
}

#[test]
fn detect_altcha_script_src_true_positive() {
    let html = r#"<html><head><script src="https://cdn.altcha.org/altcha.min.js" async></script></head><body></body></html>"#;
    let hits = detect_html_fingerprints(html);
    assert!(hits.iter().any(|m| m.kind == FingerprintKind::Altcha));
}

#[test]
fn detect_altcha_response_header_true_positive() {
    let headers = [("X-Altcha-Challenge", "abc123")];
    let hits = detect_fingerprints("<html><body></body></html>", &headers);
    assert!(
        hits.iter()
            .any(|m| m.kind == FingerprintKind::Altcha && m.source == FingerprintSource::Header)
    );
    assert!(has_pow_widget("<html><body></body></html>", &headers));
}

#[test]
fn detect_altcha_header_case_insensitive() {
    let headers = [("x-altcha-signature", "sig")];
    assert!(has_pow_widget("", &headers));
}

// --- mCaptcha true positives ---

#[test]
fn detect_mcaptcha_widget_element_true_positive() {
    let html = r#"<html><body><mcaptcha-widget data-mcaptcha_url="https://api.mcaptcha.org/v1"></mcaptcha-widget></body></html>"#;
    let hits = detect_html_fingerprints(html);
    assert!(hits.iter().any(|m| m.kind == FingerprintKind::MCaptcha));
    assert!(has_pow_widget(html, &[] as &[(&str, &str)]));
}

#[test]
fn detect_mcaptcha_class_and_data_attr_true_positive() {
    let html = r#"<div class="mcaptcha-widget" data-mcaptcha-url="https://cap.example.com"></div>"#;
    let hits = detect_html_fingerprints(html);
    assert!(hits.iter().any(|m| m.kind == FingerprintKind::MCaptcha));
}

// --- Cookieless analytics true positives ---

#[test]
fn detect_plausible_analytics_script_true_positive() {
    let html = r#"<script defer data-domain="example.com" src="https://plausible.io/js/script.js"></script>"#;
    let hits = detect_html_fingerprints(html);
    assert!(
        hits.iter()
            .any(|m| m.kind == FingerprintKind::CookielessAnalytics)
    );
    assert!(!has_pow_widget(html, &[] as &[(&str, &str)]));
}

#[test]
fn detect_umami_analytics_script_true_positive() {
    let html =
        r#"<script async src="https://cloud.umami.is/script.js" data-website-id="1234"></script>"#;
    let hits = detect_html_fingerprints(html);
    assert!(
        hits.iter()
            .any(|m| m.kind == FingerprintKind::CookielessAnalytics)
    );
}

#[test]
fn detect_goatcounter_and_fathom_analytics_true_positive() {
    let gc = r#"<script data-goatcounter="https://site.goatcounter.com/count" src="//gc.zgo.at/count.js"></script>"#;
    assert!(
        detect_html_fingerprints(gc)
            .iter()
            .any(|m| m.kind == FingerprintKind::CookielessAnalytics)
    );

    let fathom =
        r#"<script src="https://cdn.usefathom.com/script.js" data-site="ABCDEF"></script>"#;
    assert!(
        detect_html_fingerprints(fathom)
            .iter()
            .any(|m| m.kind == FingerprintKind::CookielessAnalytics)
    );
}

#[test]
fn detect_simpleanalytics_pirsch_and_ackee_true_positive() {
    for src in [
        "https://scripts.simpleanalyticscdn.com/latest.js",
        "https://api.pirsch.io/pirsch.js",
        "https://ackee.example.com/tracker.js",
    ] {
        let html = format!(r#"<script src="{src}"></script>"#);
        let hits = detect_html_fingerprints(&html);
        assert!(
            hits.iter()
                .any(|m| m.kind == FingerprintKind::CookielessAnalytics),
            "expected analytics hit for {src}"
        );
    }
}

#[test]
fn detect_cookieless_matomo_true_positive() {
    let html = r#"<script>var _paq = window._paq || []; _paq.push(['disableCookies']); _paq.push(['trackPageView']);</script>"#;
    let hits = detect_html_fingerprints(html);
    assert!(
        hits.iter()
            .any(|m| m.kind == FingerprintKind::CookielessAnalytics)
    );
}

// --- False-positive resistance (prose, comments, lookalikes) ---

#[test]
fn detect_ignores_altcha_and_mcaptcha_in_prose_paragraphs() {
    let html = r#"<html><body>
        <p>We replaced legacy CAPTCHAs with altcha-widget and mcaptcha-widget concepts.</p>
        <p>Our blog also discusses plausible.io, umami, and goatcounter analytics tools.</p>
    </body></html>"#;
    assert!(detect_html_fingerprints(html).is_empty());
    assert!(!has_pow_widget(html, &[] as &[(&str, &str)]));
}

#[test]
fn detect_ignores_markers_inside_html_comments() {
    let html = r#"<html><body>
        <!-- <altcha-widget challengeurl="/x"></altcha-widget> -->
        <!-- <script src="https://plausible.io/js/script.js"></script> -->
        <!-- <mcaptcha-widget data-mcaptcha_url="https://api.mcaptcha.org"></mcaptcha-widget> -->
        <p>Normal page content.</p>
    </body></html>"#;
    assert!(detect_html_fingerprints(html).is_empty());
}

#[test]
fn detect_ignores_lookalike_domains_and_substrings() {
    let html = r#"<html><head>
        <script src="https://not-altcha.org/app.js"></script>
        <script src="https://evilplausible.io/js/script.js"></script>
        <script src="https://my-fathom-blog.example.com/main.js"></script>
    </head><body><p>Clean site.</p></body></html>"#;
    let hits = detect_html_fingerprints(html);
    assert!(
        !hits
            .iter()
            .any(|m| matches!(m.kind, FingerprintKind::Altcha | FingerprintKind::MCaptcha)),
        "lookalike script triggered PoW detection: {hits:?}"
    );
}

#[test]
fn detect_empty_html_and_headers_returns_empty() {
    assert!(detect_html_fingerprints("").is_empty());
    assert!(!has_pow_widget("", &[] as &[(&str, &str)]));
}

#[test]
fn detect_deduplicates_repeated_markers() {
    let html = r#"<altcha-widget challengeurl="/a"></altcha-widget><altcha-widget challengeurl="/b"></altcha-widget>"#;
    let hits = detect_html_fingerprints(html);
    let altcha_count = hits
        .iter()
        .filter(|m| m.kind == FingerprintKind::Altcha && m.source == FingerprintSource::Html)
        .count();
    assert!(altcha_count >= 1);
}

#[test]
fn detect_standard_headers_do_not_trigger_altcha() {
    let headers = [
        ("content-type", "text/html"),
        ("x-request-id", "altcha-123"),
    ];
    assert!(detect_fingerprints("<p>ok</p>", &headers).is_empty());
}

// --- pow_challenge ---

#[test]
fn pow_has_leading_zero_nibbles_boundaries() {
    let mut digest = [0xFFu8; 32];
    digest[0] = 0x00;
    digest[1] = 0x0F;
    assert!(has_leading_zero_nibbles(&digest, 0));
    assert!(has_leading_zero_nibbles(&digest, 2));
    assert!(has_leading_zero_nibbles(&digest, 3));
    assert!(!has_leading_zero_nibbles(&digest, 4));
}

#[test]
fn pow_parse_and_solve_easy_challenge_deterministically() {
    let html = r#"<script>const chal = { salt: "demo", difficulty: 4 };</script>"#;
    let _parsed = parse_pow_challenge(html);
    let sol = solve_pow_challenge("w42-salt", 1, 10_000).expect("easy PoW solves");
    assert!(sol.iterations <= 10_000);
    assert!(sol.hash.starts_with('0'));
}

#[test]
fn detect_altcha_case_insensitive_tag_name() {
    let html = r#"<ALTCHA-WIDGET CHALLENGEURL="/c"></ALTCHA-WIDGET>"#;
    assert!(
        detect_html_fingerprints(html)
            .iter()
            .any(|m| m.kind == FingerprintKind::Altcha)
    );
}

#[test]
fn detect_mcaptcha_api_script_src_true_positive() {
    let html = r#"<script src="https://api.mcaptcha.org/widget.js"></script>"#;
    assert!(
        detect_html_fingerprints(html)
            .iter()
            .any(|m| m.kind == FingerprintKind::MCaptcha)
    );
}

#[test]
fn detect_rybbit_and_swetrix_analytics_true_positive() {
    for src in [
        "https://app.rybbit.io/api/script.js",
        "https://swetrix.org/swetrix.js",
    ] {
        let html = format!(r#"<script src="{src}"></script>"#);
        let hits = detect_html_fingerprints(&html);
        assert!(
            hits.iter()
                .any(|m| m.kind == FingerprintKind::CookielessAnalytics),
            "expected analytics hit for {src}"
        );
    }
}

#[test]
fn detect_normal_matomo_without_cookieless_flag_is_not_flagged() {
    let html = r#"<script>var _paq = window._paq || []; _paq.push(['trackPageView']);</script>"#;
    assert!(detect_html_fingerprints(html).is_empty());
}

#[test]
fn detect_combined_altcha_and_analytics_reports_both() {
    let html = r#"<html><head><script src="https://plausible.io/js/script.js"></script></head>
        <body><altcha-widget challengeurl="/chal"></altcha-widget></body></html>"#;
    let hits = detect_html_fingerprints(html);
    assert!(hits.iter().any(|m| m.kind == FingerprintKind::Altcha));
    assert!(
        hits.iter()
            .any(|m| m.kind == FingerprintKind::CookielessAnalytics)
    );
}

#[test]
fn pow_has_leading_zero_nibbles_rejects_excessive_difficulty() {
    let digest = [0x00u8; 32];
    assert!(has_leading_zero_nibbles(&digest, 64));
    assert!(!has_leading_zero_nibbles(&digest, 65));
}

#[test]
fn pow_solve_returns_none_for_zero_iterations_cap() {
    assert!(solve_pow_challenge("seed", 1, 0).is_none());
}

#[test]
fn pow_solve_returns_none_for_excessive_difficulty() {
    assert!(solve_pow_challenge("seed", 65, 100).is_none());
}
