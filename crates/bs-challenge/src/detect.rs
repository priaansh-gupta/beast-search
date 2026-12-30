//! Detection fingerprints for proof-of-work widgets and cookie-free analytics.
//!
//! This module performs **detection and honest reporting only**. It never
//! solves, clicks through, or bypasses ALTCHA, mCaptcha, or any other challenge
//! widget.
//!
//! Matching inspects parsed DOM elements, attributes, `<script>` URLs, inline
//! script bodies, and HTTP response headers so benign prose, documentation
//! links, `<code>`/`<pre>` blocks, and HTML comments do not trigger false
//! positives.

use scraper::{Html, Selector};
use url::Url;

/// Category of a detected page or response fingerprint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FingerprintKind {
    /// ALTCHA proof-of-work widget (`<altcha-widget>`, `altcha.org` script,
    /// `challengeurl` attribute on `<altcha-widget>`, or `x-altcha-*` HTTP headers).
    Altcha,
    /// mCaptcha proof-of-work widget (`<mcaptcha-widget>`, `.mcaptcha-widget`,
    /// `data-mcaptcha_url`/`data-mcaptcha-url`, or `api.mcaptcha.org`).
    MCaptcha,
    /// Cookie-free analytics script or marker (`plausible.io`, `umami`,
    /// `fathom`, `simpleanalytics`, `goatcounter`, `ackee`, `pirsch`,
    /// `swetrix`, `rybbit`, cookieless `matomo`).
    CookielessAnalytics,
}

/// Where a fingerprint marker was observed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FingerprintSource {
    /// Matched inside the parsed HTML document DOM/scripts.
    Html,
    /// Matched inside an HTTP response header name.
    Header,
}

/// A single fingerprint match reported by [`detect_fingerprints`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FingerprintMatch {
    /// High-level fingerprint category.
    pub kind: FingerprintKind,
    /// Canonical lowercase marker string that matched.
    pub marker: &'static str,
    /// Whether the match originated from HTML or HTTP headers.
    pub source: FingerprintSource,
}

const ALTCHA_HEADER_PREFIX: &str = "x-altcha-";
const MATOMO_COOKIELESS_MARKERS: &[&str] = &["disablecookies", "disable_cookies", "cookieless"];

/// Detects ALTCHA, mCaptcha, and cookie-free analytics markers in `html`.
///
/// Detection is case-insensitive, DOM-aware, and strictly read-only. Returns
/// an empty vector when no known markers are present.
#[must_use]
pub fn detect_html_fingerprints(html: &str) -> Vec<FingerprintMatch> {
    let empty: [(&str, &str); 0] = [];
    detect_fingerprints(html, &empty)
}

/// Detects ALTCHA, mCaptcha, and cookie-free analytics markers in `html` and
/// HTTP response `headers`.
///
/// Detection is case-insensitive, DOM-aware, and strictly read-only. Each
/// matching marker is reported at most once per `(kind, marker, source)`.
#[must_use]
pub fn detect_fingerprints<K, V>(html: &str, headers: &[(K, V)]) -> Vec<FingerprintMatch>
where
    K: AsRef<str>,
    V: AsRef<str>,
{
    let mut matches = Vec::new();
    let doc = Html::parse_document(html);

    detect_altcha_dom(&doc, &mut matches);
    detect_mcaptcha_dom(&doc, &mut matches);
    detect_analytics_dom(&doc, &mut matches);

    for (name, _value) in headers {
        let lower_name = name.as_ref().to_ascii_lowercase();
        if lower_name.starts_with(ALTCHA_HEADER_PREFIX) {
            push_unique(
                &mut matches,
                FingerprintKind::Altcha,
                ALTCHA_HEADER_PREFIX,
                FingerprintSource::Header,
            );
            break;
        }
    }

    matches
}

/// Returns `true` if any proof-of-work widget (`ALTCHA` or `mCaptcha`) is
/// detected in `html` or `headers`.
#[must_use]
pub fn has_pow_widget<K, V>(html: &str, headers: &[(K, V)]) -> bool
where
    K: AsRef<str>,
    V: AsRef<str>,
{
    detect_fingerprints(html, headers)
        .iter()
        .any(|m| matches!(m.kind, FingerprintKind::Altcha | FingerprintKind::MCaptcha))
}

fn push_unique(
    matches: &mut Vec<FingerprintMatch>,
    kind: FingerprintKind,
    marker: &'static str,
    source: FingerprintSource,
) {
    let candidate = FingerprintMatch {
        kind,
        marker,
        source,
    };
    if !matches.contains(&candidate) {
        matches.push(candidate);
    }
}

fn parse_url_like(raw: &str) -> Option<Url> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(u) = Url::parse(trimmed) {
        return Some(u);
    }
    if trimmed.starts_with("//") {
        return Url::parse(&format!("https:{trimmed}")).ok();
    }
    None
}

fn host_matches(host: &str, domain: &str) -> bool {
    let h = host.to_ascii_lowercase();
    let d = domain.to_ascii_lowercase();
    h == d || h.ends_with(&format!(".{d}"))
}

fn url_has_host(raw: &str, domain: &str) -> bool {
    parse_url_like(raw)
        .and_then(|u| u.host_str().map(|h| host_matches(h, domain)))
        .unwrap_or(false)
}

fn detect_altcha_dom(doc: &Html, matches: &mut Vec<FingerprintMatch>) {
    if let Ok(sel) = Selector::parse("altcha-widget") {
        for el in doc.select(&sel) {
            push_unique(
                matches,
                FingerprintKind::Altcha,
                "altcha-widget",
                FingerprintSource::Html,
            );
            if el.value().attr("challengeurl").is_some() {
                push_unique(
                    matches,
                    FingerprintKind::Altcha,
                    "challengeurl",
                    FingerprintSource::Html,
                );
            }
        }
    }

    if let Ok(sel) = Selector::parse("script[src]") {
        for el in doc.select(&sel) {
            if let Some(src) = el.value().attr("src")
                && url_has_host(src, "altcha.org")
            {
                push_unique(
                    matches,
                    FingerprintKind::Altcha,
                    "altcha.org",
                    FingerprintSource::Html,
                );
            }
        }
    }
}

fn detect_mcaptcha_dom(doc: &Html, matches: &mut Vec<FingerprintMatch>) {
    let mut found_any = false;

    if let Ok(sel) = Selector::parse(
        "mcaptcha-widget, .mcaptcha-widget, [data-mcaptcha_url], [data-mcaptcha-url], [data-mcaptcha-sitekey]",
    ) {
        for el in doc.select(&sel) {
            found_any = true;
            push_unique(
                matches,
                FingerprintKind::MCaptcha,
                "mcaptcha-widget",
                FingerprintSource::Html,
            );
            for attr in ["data-mcaptcha_url", "data-mcaptcha-url"] {
                if let Some(val) = el.value().attr(attr)
                    && url_has_host(val, "api.mcaptcha.org")
                {
                    push_unique(
                        matches,
                        FingerprintKind::MCaptcha,
                        "api.mcaptcha.org",
                        FingerprintSource::Html,
                    );
                }
            }
        }
    }

    if let Ok(sel) = Selector::parse("script[src], iframe[src]") {
        for el in doc.select(&sel) {
            if let Some(src) = el.value().attr("src") {
                if url_has_host(src, "api.mcaptcha.org") {
                    found_any = true;
                    push_unique(
                        matches,
                        FingerprintKind::MCaptcha,
                        "api.mcaptcha.org",
                        FingerprintSource::Html,
                    );
                } else if url_has_host(src, "mcaptcha.org") {
                    found_any = true;
                }
            }
        }
    }

    if found_any {
        push_unique(
            matches,
            FingerprintKind::MCaptcha,
            "mcaptcha",
            FingerprintSource::Html,
        );
    }
}

fn detect_analytics_dom(doc: &Html, matches: &mut Vec<FingerprintMatch>) {
    let mut has_matomo_script = false;
    let mut has_inline_matomo_ref = false;
    let mut has_inline_cookieless = false;

    if let Ok(sel) = Selector::parse("script") {
        for el in doc.select(&sel) {
            let val = el.value();

            if val.attr("data-goatcounter").is_some() {
                push_unique(
                    matches,
                    FingerprintKind::CookielessAnalytics,
                    "goatcounter",
                    FingerprintSource::Html,
                );
            }
            if val.attr("data-ackee-server").is_some() || val.attr("data-ackee-domain-id").is_some()
            {
                push_unique(
                    matches,
                    FingerprintKind::CookielessAnalytics,
                    "ackee",
                    FingerprintSource::Html,
                );
            }

            if let Some(src) = val.attr("src") {
                let lower_src = src.to_ascii_lowercase();
                if url_has_host(src, "plausible.io")
                    || (val.attr("data-domain").is_some() && lower_src.contains("plausible"))
                {
                    push_unique(
                        matches,
                        FingerprintKind::CookielessAnalytics,
                        "plausible.io",
                        FingerprintSource::Html,
                    );
                }
                if url_has_host(src, "umami.is")
                    || (val.attr("data-website-id").is_some() && lower_src.contains("umami"))
                    || lower_src.contains("/umami.js")
                    || lower_src.ends_with("umami.js")
                {
                    push_unique(
                        matches,
                        FingerprintKind::CookielessAnalytics,
                        "umami",
                        FingerprintSource::Html,
                    );
                }
                if url_has_host(src, "usefathom.com")
                    || (val.attr("data-site").is_some() && lower_src.contains("fathom"))
                {
                    push_unique(
                        matches,
                        FingerprintKind::CookielessAnalytics,
                        "fathom",
                        FingerprintSource::Html,
                    );
                }
                if url_has_host(src, "simpleanalyticscdn.com")
                    || url_has_host(src, "simpleanalytics.com")
                {
                    push_unique(
                        matches,
                        FingerprintKind::CookielessAnalytics,
                        "simpleanalytics",
                        FingerprintSource::Html,
                    );
                }
                if url_has_host(src, "goatcounter.com") {
                    push_unique(
                        matches,
                        FingerprintKind::CookielessAnalytics,
                        "goatcounter",
                        FingerprintSource::Html,
                    );
                }
                if url_has_host(src, "ackee.electerious.com")
                    || (lower_src.contains("ackee") && lower_src.contains("tracker.js"))
                {
                    push_unique(
                        matches,
                        FingerprintKind::CookielessAnalytics,
                        "ackee",
                        FingerprintSource::Html,
                    );
                }
                if url_has_host(src, "pirsch.io")
                    || (val.attr("data-code").is_some() && lower_src.contains("pirsch"))
                {
                    push_unique(
                        matches,
                        FingerprintKind::CookielessAnalytics,
                        "pirsch",
                        FingerprintSource::Html,
                    );
                }
                if url_has_host(src, "swetrix.org") {
                    push_unique(
                        matches,
                        FingerprintKind::CookielessAnalytics,
                        "swetrix",
                        FingerprintSource::Html,
                    );
                }
                if url_has_host(src, "rybbit.io")
                    || (val.attr("data-site-id").is_some() && lower_src.contains("rybbit"))
                {
                    push_unique(
                        matches,
                        FingerprintKind::CookielessAnalytics,
                        "rybbit",
                        FingerprintSource::Html,
                    );
                }
                if lower_src.contains("matomo") {
                    has_matomo_script = true;
                }
            } else {
                let inline = el.text().collect::<String>().to_ascii_lowercase();
                if inline.contains("swetrix.init(") {
                    push_unique(
                        matches,
                        FingerprintKind::CookielessAnalytics,
                        "swetrix",
                        FingerprintSource::Html,
                    );
                }
                if inline.contains("matomo") || inline.contains("_paq") {
                    has_inline_matomo_ref = true;
                }
                if MATOMO_COOKIELESS_MARKERS.iter().any(|m| inline.contains(m)) {
                    has_inline_cookieless = true;
                }
            }
        }
    }

    if (has_matomo_script || has_inline_matomo_ref) && has_inline_cookieless {
        push_unique(
            matches,
            FingerprintKind::CookielessAnalytics,
            "matomo-cookieless",
            FingerprintSource::Html,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_html_has_zero_false_positives() {
        let html = r#"<!doctype html>
        <html lang="en">
          <head><title>Example Article</title></head>
          <body>
            <h1>Hello World</h1>
            <p>Standard documentation page with no challenges or analytics.</p>
          </body>
        </html>"#;
        let headers = [("content-type", "text/html; charset=utf-8")];

        assert!(detect_fingerprints(html, &headers).is_empty());
        assert!(!has_pow_widget(html, &headers));
    }

    #[test]
    fn benign_prose_mentioning_markers_produces_zero_false_positives() {
        let html = r#"<!doctype html>
        <html lang="en">
          <head><title>Comparing Privacy Tools</title></head>
          <body>
            <article>
              <p>We reviewed altcha, altcha-widget, and altcha.org docs for self-hosted PoW.</p>
              <p>Configure the challengeUrl attribute only on actual widgets.</p>
              <p>Unlike mCaptcha (api.mcaptcha.org, mcaptcha-widget), some forms need none.</p>
              <p>Miso broth has rich umami flavor that is hard to fathom.</p>
              <p>Privacy-friendly alternatives include GoatCounter, Ackee fruit, Pirsch,
                 Swetrix, Rybbit, Plausible.io, SimpleAnalytics, and matomo cookieless mode.</p>
              <pre><code>&lt;altcha-widget challengeurl="/demo"&gt;&lt;/altcha-widget&gt;</code></pre>
              <a href="https://altcha.org">Learn about ALTCHA</a>
              <!-- altcha-widget mcaptcha-widget plausible.io ackee pirsch swetrix rybbit -->
            </article>
          </body>
        </html>"#;
        let headers = [("content-type", "text/html; charset=utf-8")];

        assert!(
            detect_fingerprints(html, &headers).is_empty(),
            "benign prose must not trigger detections: {:?}",
            detect_fingerprints(html, &headers)
        );
        assert!(!has_pow_widget(html, &headers));
    }

    #[test]
    fn detects_altcha_html_markers() {
        let html = r#"<form>
          <script async defer src="https://cdn.altcha.org/altcha.min.js"></script>
          <altcha-widget challengeurl="/api/altcha/challenge"></altcha-widget>
        </form>"#;
        let empty: [(&str, &str); 0] = [];
        let matches = detect_fingerprints(html, &empty);

        assert!(matches.iter().any(|m| {
            m.kind == FingerprintKind::Altcha
                && m.marker == "altcha-widget"
                && m.source == FingerprintSource::Html
        }));
        assert!(matches.iter().any(|m| {
            m.kind == FingerprintKind::Altcha
                && m.marker == "altcha.org"
                && m.source == FingerprintSource::Html
        }));
        assert!(matches.iter().any(|m| {
            m.kind == FingerprintKind::Altcha
                && m.marker == "challengeurl"
                && m.source == FingerprintSource::Html
        }));
        assert!(has_pow_widget(html, &empty));
    }

    #[test]
    fn detects_altcha_header_case_insensitively() {
        let html = "<html><body>ok</body></html>";
        let headers = [
            ("X-Altcha-Config", "difficulty=4"),
            ("X-Altcha-Token", "abc"),
        ];
        let matches = detect_fingerprints(html, &headers);

        assert_eq!(matches.len(), 1);
        assert_eq!(matches[0].kind, FingerprintKind::Altcha);
        assert_eq!(matches[0].marker, "x-altcha-");
        assert_eq!(matches[0].source, FingerprintSource::Header);
        assert!(has_pow_widget(html, &headers));
    }

    #[test]
    fn detects_mcaptcha_markers() {
        let html = r#"<div class="mcaptcha-widget" data-mcaptcha_url="https://api.mcaptcha.org/widget"></div>"#;
        let empty: [(&str, &str); 0] = [];
        let matches = detect_fingerprints(html, &empty);

        assert!(
            matches
                .iter()
                .any(|m| { m.kind == FingerprintKind::MCaptcha && m.marker == "api.mcaptcha.org" })
        );
        assert!(
            matches
                .iter()
                .any(|m| { m.kind == FingerprintKind::MCaptcha && m.marker == "mcaptcha-widget" })
        );
        assert!(
            matches
                .iter()
                .any(|m| { m.kind == FingerprintKind::MCaptcha && m.marker == "mcaptcha" })
        );
        assert!(has_pow_widget(html, &empty));
    }

    #[test]
    fn detects_mcaptcha_script_and_iframe() {
        let script_html =
            r#"<script src="https://api.mcaptcha.org/widget/mcaptcha.js" defer></script>"#;
        let iframe_html = r#"<iframe src="https://api.mcaptcha.org/widget?sitekey=abc"></iframe>"#;
        let empty: [(&str, &str); 0] = [];

        assert!(has_pow_widget(script_html, &empty));
        assert!(has_pow_widget(iframe_html, &empty));
    }

    #[test]
    fn detects_cookieless_analytics_markers() {
        let html = r#"
          <script defer data-domain="example.com" src="https://plausible.io/js/script.js"></script>
          <script defer src="https://analytics.example.com/umami.js"></script>
          <script src="https://cdn.usefathom.com/script.js" data-site="ABCDEF"></script>
          <script async src="https://scripts.simpleanalyticscdn.com/latest.js"></script>
          <script data-goatcounter="https://example.goatcounter.com/count"></script>
          <script async src="https://ackee.example.com/tracker.js" data-ackee-server="https://ackee.example.com" data-ackee-domain-id="abc"></script>
          <script defer src="https://api.pirsch.io/pa.js" id="pianjs" data-code="xyz"></script>
          <script src="https://swetrix.org/swetrix.js" defer></script>
          <script defer src="https://app.rybbit.io/api/script.js" data-site-id="123"></script>
          <script>_paq.push(['disableCookies']); // matomo cookieless</script>
        "#;
        let matches = detect_html_fingerprints(html);
        let markers: Vec<&str> = matches
            .iter()
            .filter(|m| m.kind == FingerprintKind::CookielessAnalytics)
            .map(|m| m.marker)
            .collect();

        for expected in [
            "plausible.io",
            "umami",
            "fathom",
            "simpleanalytics",
            "goatcounter",
            "ackee",
            "pirsch",
            "swetrix",
            "rybbit",
            "matomo-cookieless",
        ] {
            assert!(
                markers.contains(&expected),
                "missing expected marker {expected} in {markers:?}"
            );
        }
        assert!(!has_pow_widget(html, &[] as &[(&str, &str)]));
    }

    #[test]
    fn detects_self_hosted_analytics_via_data_attrs_and_inline_init() {
        let html = r#"
          <script defer src="https://stats.example.org/tracker.js" data-ackee-server="https://stats.example.org"></script>
          <script defer src="https://stats.example.org/p.js" data-code="pirsch-code"></script>
          <script defer src="https://stats.example.org/s.js" data-site-id="rybbit-id"></script>
          <script>window.addEventListener('load', () => swetrix.init('pid'));</script>
        "#;
        let markers: Vec<&str> = detect_html_fingerprints(html)
            .into_iter()
            .map(|m| m.marker)
            .collect();

        assert!(markers.contains(&"ackee"));
        assert!(markers.contains(&"swetrix"));
        // data-code / data-site-id without vendor host/path should not falsely fire.
        assert!(!markers.contains(&"pirsch"));
        assert!(!markers.contains(&"rybbit"));
    }

    #[test]
    fn detects_self_hosted_pirsch_and_rybbit_with_vendor_path() {
        let html = r#"
          <script defer src="https://stats.example.org/pirsch.js" data-code="abc"></script>
          <script defer src="https://stats.example.org/rybbit.js" data-site-id="42"></script>
        "#;
        let markers: Vec<&str> = detect_html_fingerprints(html)
            .into_iter()
            .map(|m| m.marker)
            .collect();

        assert!(markers.contains(&"pirsch"));
        assert!(markers.contains(&"rybbit"));
    }

    #[test]
    fn spoofed_lookalike_hosts_do_not_trigger() {
        let html = r#"
          <script src="https://notaltcha.org/app.js"></script>
          <script src="https://evil-altcha.org.example.com/app.js"></script>
          <script src="https://myplausible.io/app.js"></script>
          <script src="https://fake-swetrix.org/app.js"></script>
          <script src="https://notrybbit.io/app.js"></script>
          <script src="https://pirsch.io.attacker.test/app.js"></script>
        "#;
        assert!(
            detect_html_fingerprints(html).is_empty(),
            "lookalike hosts must not match"
        );
    }

    #[test]
    fn plain_matomo_without_cookieless_marker_is_not_flagged() {
        let html = r#"<script src="https://stats.example.com/matomo.js"></script>"#;
        assert!(detect_html_fingerprints(html).is_empty());
    }
}
