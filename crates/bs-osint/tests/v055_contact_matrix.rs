//! Macro-expanded integration test matrix for `bs-osint` v0.5.5 contact discovery
//! and RDAP vCard extraction.

use bs_osint::contact::{
    ContactConfidence, MxProviderHint, classify_mx_provider, extract_public_contacts_from_html,
    generate_email_pattern_hints, normalize_e164, parse_humans_txt, parse_security_txt,
};
use bs_osint::rdap::extract_rdap_contacts;
use serde_json::json;

// ============================================================================
// 1. contact::normalize_e164 — exhaustive global matrix
// ============================================================================

macro_rules! e164_tests {
    ($($name:ident => $raw:expr, $cc:expr, $expected:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(normalize_e164($raw, $cc).as_deref(), $expected);
            }
        )*
    };
}

e164_tests! {
    // International formatted numbers
    e164_us_parens => "+1 (415) 555-2671", None, Some("+14155552671");
    e164_us_dots => "+1.512.555.0199", None, Some("+15125550199");
    e164_uk_spaces => "+44 20 7946 0958", None, Some("+442079460958");
    e164_in_mobile => "+91 98765 43210", None, Some("+919876543210");
    e164_de_berlin => "+49 30 901820", None, Some("+4930901820");
    e164_jp_tokyo => "+81-3-1234-5678", None, Some("+81312345678");
    e164_au_sydney => "+61 2 9374 4000", None, Some("+61293744000");
    e164_fr_paris => "+33 1 42 68 53 00", None, Some("+33142685300");
    e164_br_sp => "+55 11 91234-5678", None, Some("+5511912345678");
    e164_sg => "+65 6123 4567", None, Some("+6561234567");
    // tel: scheme
    e164_tel_lower => "tel:+1-800-555-0100", None, Some("+18005550100");
    e164_tel_upper => "TEL:+44 20 7946 0958", None, Some("+442079460958");
    e164_tel_with_spaces => "  tel:  +49 30 901820  ", None, Some("+4930901820");
    // Extensions
    e164_ext_dot => "+1 (415) 555-2671 ext. 123", None, Some("+14155552671");
    e164_ext_word => "+44 20 7946 0958 ext 45", None, Some("+442079460958");
    e164_extension_full => "+1-800-555-0199 extension 9", None, Some("+18005550199");
    e164_ext_x => "+1-800-555-0199 x42", None, Some("+18005550199");
    e164_ext_semicolon => "+1-800-555-0199;ext=7", None, Some("+18005550199");
    e164_ext_hash => "+1-800-555-0199#101", None, Some("+18005550199");
    // 00 IDD prefix
    e164_idd_00_de => "00 49 30 901820", None, Some("+4930901820");
    e164_idd_00_uk => "00442079460958", None, Some("+442079460958");
    e164_idd_00_too_short => "0012345", None, None;
    e164_idd_00_triple_zero => "00012345678", None, None;
    // Trunk 0 stripping with default_country_code
    e164_trunk_uk_cc_plus => "020 7946 0958", Some("+44"), Some("+442079460958");
    e164_trunk_uk_cc_bare => "020 7946 0958", Some("44"), Some("+442079460958");
    e164_trunk_de => "030 901820", Some("49"), Some("+4930901820");
    e164_trunk_in => "09876543210", Some("+91"), Some("+919876543210");
    e164_trunk_au => "02 9374 4000", Some("61"), Some("+61293744000");
    e164_trunk_jp => "03-1234-5678", Some("81"), Some("+81312345678");
    e164_national_us_cc => "(415) 555-2671", Some("1"), Some("+14155552671");
    e164_already_prefixed_cc_11 => "14155552671", Some("1"), Some("+14155552671");
    // Boundary lengths
    e164_min_7_digits => "+1234567", None, Some("+1234567");
    e164_max_15_digits => "+123456789012345", None, Some("+123456789012345");
    // Malformed / invalid
    e164_empty => "", None, None;
    e164_whitespace => "   \t\n  ", None, None;
    e164_non_digits => "not-a-phone", None, None;
    e164_only_ext => "ext. 123", None, None;
    e164_too_short_6 => "+123456", None, None;
    e164_too_long_16 => "+1234567890123456", None, None;
    e164_too_long_20 => "+12345678901234567890", None, None;
    e164_leading_zero => "+0123456789", None, None;
    e164_invalid_cc_zero => "4155552671", Some("0"), None;
    e164_invalid_cc_empty => "4155552671", Some(""), None;
    e164_invalid_cc_alpha => "4155552671", Some("abc"), None;
    e164_plus_only => "+", None, None;
    e164_tel_only => "tel:", None, None;
}

// ============================================================================
// 2. contact::parse_security_txt — RFC 9116 matrix
// ============================================================================

#[test]
fn security_txt_extracts_all_directives_and_skips_comments_blanks_unknowns() {
    let doc = r#"
# Top comment
   # Indented comment

Contact: mailto:security@example.com
CONTACT: MAILTO:SEC-OPS@EXAMPLE.COM?subject=vuln
Contact: tel:+1-415-555-0100
contact: TEL:+44 20 7946 0958
Contact: https://example.com/report
CoNtAcT: http://example.com/legacy-report
Contact: irc://irc.example.com/sec
Contact: mailto:not-an-email
Policy: https://example.com/policy
Encryption: https://example.com/pgp.asc
Expires: 2028-01-01T00:00:00Z
Preferred-Languages: en, de
MalformedLineWithoutColon
Policy:
"#;
    let src = "https://example.com/.well-known/security.txt";
    let recs = parse_security_txt(doc, src);
    assert!(recs.iter().all(|r| r.source_url == src));
    assert!(
        recs.iter()
            .all(|r| r.confidence == ContactConfidence::VerifiedPublicPage && r.verified)
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "email" && r.value == "security@example.com")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "email" && r.value == "sec-ops@example.com")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "phone" && r.value == "+14155550100")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "phone" && r.value == "+442079460958")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "contact_url" && r.value == "https://example.com/report")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "contact_url" && r.value == "http://example.com/legacy-report")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "contact" && r.value == "irc://irc.example.com/sec")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "security_policy" && r.value == "https://example.com/policy")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "encryption_key" && r.value == "https://example.com/pgp.asc")
    );
    assert!(!recs.iter().any(|r| r.value.contains("not-an-email")));
    assert_eq!(recs.len(), 9);
}

#[test]
fn security_txt_deduplicates_case_insensitively() {
    let doc = "Contact: mailto:Sec@Example.com\ncontact: mailto:sec@example.com\n";
    let recs = parse_security_txt(doc, "https://example.com/.well-known/security.txt");
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].value, "sec@example.com");
}

#[test]
fn security_txt_empty_returns_empty() {
    assert!(parse_security_txt("", "https://example.com/.well-known/security.txt").is_empty());
    assert!(
        parse_security_txt(
            "# only comment\n\n",
            "https://example.com/.well-known/security.txt"
        )
        .is_empty()
    );
}

// ============================================================================
// 3. contact::parse_humans_txt — matrix
// ============================================================================

#[test]
fn humans_txt_extracts_emails_urls_handles_and_ignores_email_domains() {
    let doc = r#"
/* TEAM */
Founder: Alice Smith
Email: Alice@Example.Org
Twitter: @Alice_Dev.
Mastodon: @team-ops
Site: https://example.org/alice,
Docs: http://docs.example.org/guide)!
BadHandle: @a
"#;
    let src = "https://example.org/humans.txt";
    let recs = parse_humans_txt(doc, src);
    assert!(
        recs.iter()
            .any(|r| r.kind == "email" && r.value == "alice@example.org")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "social_handle" && r.value == "@alice_dev")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "social_handle" && r.value == "@team-ops")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "profile_url" && r.value == "https://example.org/alice")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "profile_url" && r.value == "http://docs.example.org/guide")
    );
    assert!(!recs.iter().any(|r| r.value == "@example.org"));
    assert!(!recs.iter().any(|r| r.value == "@a"));
    assert!(
        recs.iter()
            .all(|r| r.confidence == ContactConfidence::VerifiedPublicPage && r.verified)
    );
}

// ============================================================================
// 4. contact::classify_mx_provider — exhaustive provider matrix
// ============================================================================

macro_rules! mx_provider_tests {
    ($($name:ident => [$($mx:expr),*], $expected:expr, $label:expr, $is_null:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let hosts: Vec<String> = vec![$($mx.to_owned()),*];
                let hint = classify_mx_provider(&hosts);
                assert_eq!(hint, $expected);
                assert_eq!(hint.label(), $label);
                assert_eq!(hint.is_null_mx(), $is_null);
            }
        )*
    };
}

mx_provider_tests! {
    mx_google_aspmx => ["10 aspmx.l.google.com."], MxProviderHint::GoogleWorkspace, "Google Workspace", false;
    mx_google_smtp => ["smtp.google.com"], MxProviderHint::GoogleWorkspace, "Google Workspace", false;
    mx_google_alt => ["20 alt1.aspmx.l.google.com."], MxProviderHint::GoogleWorkspace, "Google Workspace", false;
    mx_google_googlemail => ["mail.googlemail.com"], MxProviderHint::GoogleWorkspace, "Google Workspace", false;
    mx_google_subdomain => ["mx.google.com."], MxProviderHint::GoogleWorkspace, "Google Workspace", false;
    mx_ms365_protection => ["example-com.mail.protection.outlook.com."], MxProviderHint::Microsoft365, "Microsoft 365", false;
    mx_ms365_outlook => ["0 tenant.outlook.com"], MxProviderHint::Microsoft365, "Microsoft 365", false;
    mx_proton_primary => ["10 mail.protonmail.ch."], MxProviderHint::Proton, "Proton", false;
    mx_proton_sec => ["20 mailsec.protonmail.ch"], MxProviderHint::Proton, "Proton", false;
    mx_proton_me => ["mx.proton.me"], MxProviderHint::Proton, "Proton", false;
    mx_fastmail_me1 => ["10 in1-smtp.messagingengine.com."], MxProviderHint::Fastmail, "Fastmail", false;
    mx_fastmail_direct => ["mx.fastmail.com"], MxProviderHint::Fastmail, "Fastmail", false;
    mx_zoho_com => ["10 mx.zoho.com."], MxProviderHint::Zoho, "Zoho", false;
    mx_zoho_eu => ["mx.zoho.eu"], MxProviderHint::Zoho, "Zoho", false;
    mx_zoho_in => ["mx.zoho.in"], MxProviderHint::Zoho, "Zoho", false;
    mx_zoho_au => ["mx.zoho.com.au"], MxProviderHint::Zoho, "Zoho", false;
    mx_zoho_mail => ["mx.zohomail.com"], MxProviderHint::Zoho, "Zoho", false;
    mx_cf_route1 => ["route1.mx.cloudflare.net."], MxProviderHint::CloudflareEmailRouting, "Cloudflare Email Routing", false;
    mx_cf_apex => ["mx.cloudflare.net"], MxProviderHint::CloudflareEmailRouting, "Cloudflare Email Routing", false;
    mx_null_dot => ["."], MxProviderHint::NullMx, "Null-MX (RFC 7505)", true;
    mx_null_prio_dot => ["0 ."], MxProviderHint::NullMx, "Null-MX (RFC 7505)", true;
    mx_null_padded => ["  0   .  "], MxProviderHint::NullMx, "Null-MX (RFC 7505)", true;
    mx_custom_selfhosted => ["10 mail.selfhosted.example."], MxProviderHint::Custom("mail.selfhosted.example".to_owned()), "Custom", false;
    mx_custom_ignores_null_when_mixed => [".", "mail.backup.example"], MxProviderHint::Custom("mail.backup.example".to_owned()), "Custom", false;
    mx_empty => [], MxProviderHint::None, "None", false;
    mx_whitespace_only => ["   ", ""], MxProviderHint::None, "None", false;
}

// ============================================================================
// 5. contact::generate_email_pattern_hints — safety invariant matrix
// ============================================================================

macro_rules! email_pattern_tests {
    ($($name:ident => $first:expr, $last:expr, $domain:expr, $expected_len:expr, $contains:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let hints = generate_email_pattern_hints($first, $last, $domain);
                assert_eq!(hints.len(), $expected_len);
                for h in &hints {
                    assert_eq!(h.confidence, ContactConfidence::PatternGuess);
                    assert!(!h.verified);
                    assert_eq!(h.kind, "email");
                }
                if let Some(needle) = $contains {
                    assert!(
                        hints.iter().any(|h| h.value == needle),
                        "expected {} in {:?}",
                        needle,
                        hints.iter().map(|h| &h.value).collect::<Vec<_>>()
                    );
                }
            }
        )*
    };
}

email_pattern_tests! {
    pattern_standard => "Jane", "Doe", "EXAMPLE.COM", 7, Some("jane.doe@example.com");
    pattern_whitespace_and_case => "  Alice ", "  SMITH  ", "https://Acme.IO/about", 7, Some("alice.smith@acme.io");
    pattern_hyphen_and_apostrophe => "Mary-Jane", "O'Brien", "example.com", 7, Some("maryjane.obrien@example.com");
    pattern_unicode_stripped => "José", "Müller", "example.de", 7, Some("jos.mller@example.de");
    pattern_single_letter_dedup => "A", "B", "example.com", 5, Some("a.b@example.com");
    pattern_first_only => "Jane", "", "example.com", 1, Some("jane@example.com");
    pattern_last_only => "", "Doe", "example.com", 1, Some("doe@example.com");
    pattern_both_empty => "", "", "example.com", 0, None::<&str>;
    pattern_whitespace_only => "   ", "   ", "example.com", 0, None::<&str>;
    pattern_unicode_only => "日本語", "漢字", "example.jp", 0, None::<&str>;
    pattern_invalid_domain => "Jane", "Doe", "not-a-domain", 0, None::<&str>;
}

// ============================================================================
// 6. contact::extract_public_contacts_from_html — HTML + JSON-LD matrix
// ============================================================================

#[test]
fn html_extracts_mailto_tel_rel_me_and_filters_invalid() {
    let html = r#"
    <html><body>
      <a href="mailto:hello%40example.com?subject=Hi">Email</a>
      <a href="MAILTO:Sales@Example.Com">Sales</a>
      <a href="mailto:invalid-no-at">Bad</a>
      <a href="tel:+1%20(415)%20555-0199">Call</a>
      <a href='tel:+44-20-7946-0958'>UK</a>
      <a rel="noopener ME" href="https://mastodon.social/@example">Mastodon</a>
      <a rel='me' href='http://blog.example.com'>Blog</a>
      <a rel="me" href="/relative/path">Rel</a>
      <a rel="nofollow" href="https://other.example.com">Other</a>
    </body></html>
    "#;
    let url = "https://example.com/";
    let recs = extract_public_contacts_from_html(html, url);
    assert!(
        recs.iter()
            .any(|r| r.kind == "email" && r.value == "hello@example.com")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "email" && r.value == "sales@example.com")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "phone" && r.value == "+14155550199")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "phone" && r.value == "+442079460958")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "profile_url" && r.value == "https://mastodon.social/@example")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "profile_url" && r.value == "http://blog.example.com")
    );
    assert!(!recs.iter().any(|r| r.value == "/relative/path"));
    assert!(!recs.iter().any(|r| r.value == "https://other.example.com"));
}

#[test]
fn html_extracts_jsonld_graph_org_person_address_same_as_and_contact_point() {
    let html = r#"
    <html><head>
    <script type="application/ld+json">
    {
      "@context": "https://schema.org",
      "@graph": [
        {
          "@type": "Organization",
          "email": "mailto:org@example.com",
          "sameAs": ["https://github.com/example", "ftp://ignored.example"],
          "address": {
            "@type": "PostalAddress",
            "streetAddress": "1 Main St",
            "addressLocality": "Austin",
            "addressRegion": "TX",
            "postalCode": "78701",
            "addressCountry": "US"
          },
          "contactPoint": {
            "@type": "ContactPoint",
            "telephone": "+1 (512) 555-0144",
            "email": "support@example.com"
          }
        },
        {
          "@type": "Person",
          "email": "founder@example.com",
          "address": "42 Fleet St, London",
          "sameAs": "https://x.com/founder"
        },
        {
          "@type": "WebSite",
          "email": "ignored@example.com"
        }
      ]
    }
    </script>
    <script type="application/ld+json">{ invalid json }</script>
    </head><body></body></html>
    "#;
    let url = "https://example.com/about";
    let recs = extract_public_contacts_from_html(html, url);
    assert!(
        recs.iter()
            .any(|r| r.kind == "email" && r.value == "org@example.com")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "email" && r.value == "support@example.com")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "email" && r.value == "founder@example.com")
    );
    assert!(!recs.iter().any(|r| r.value == "ignored@example.com"));
    assert!(
        recs.iter()
            .any(|r| r.kind == "phone" && r.value == "+15125550144")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "profile_url" && r.value == "https://github.com/example")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "profile_url" && r.value == "https://x.com/founder")
    );
    assert!(!recs.iter().any(|r| r.value.starts_with("ftp://")));
    assert!(
        recs.iter()
            .any(|r| r.kind == "address" && r.value == "1 Main St, Austin, TX, 78701, US")
    );
    assert!(
        recs.iter()
            .any(|r| r.kind == "address" && r.value == "42 Fleet St, London")
    );
}

// ============================================================================
// 7. rdap::extract_rdap_contacts — roles, nested abuse, adr, mailto/tel strip
// ============================================================================

#[test]
fn rdap_extracts_all_four_roles_and_nested_abuse_entity() {
    let val = json!({
        "entities": [
            {
                "handle": "REG-1",
                "roles": ["registrar"],
                "vcardArray": ["vcard", [["fn", {}, "text", "Registrar Corp"]]],
                "entities": [
                    {
                        "handle": "ABUSE-1",
                        "roles": ["abuse"],
                        "vcardArray": ["vcard", [
                            ["fn", {}, "text", "Abuse Team"],
                            ["email", {}, "text", "MAILTO:abuse@registrar.example"],
                            ["email", {}, "text", "abuse@registrar.example"],
                            ["tel", {}, "uri", "TEL:+1-800-555-0199"]
                        ]]
                    }
                ]
            },
            {
                "handle": "OWN-1",
                "roles": ["registrant", "administrative", "technical"],
                "vcardArray": ["vcard", [
                    ["fn", {}, "text", "Alice Admin"],
                    ["org", {}, "text", ["Acme", "Labs"]],
                    ["adr", {"label": "100 Main St\nSuite 200\nAustin, TX"}, "text", ["", "", "ignored"]],
                    ["tel", {}, "uri", "tel:+1-512-555-0100"],
                    ["email", {}, "text", "mailto:alice@acme.example"]
                ]]
            }
        ]
    });

    let contacts = extract_rdap_contacts(&val);
    assert_eq!(contacts.len(), 4);

    let abuse = contacts.iter().find(|c| c.role == "abuse").unwrap();
    assert_eq!(abuse.handle.as_deref(), Some("ABUSE-1"));
    assert_eq!(abuse.emails, vec!["abuse@registrar.example"]);
    assert_eq!(abuse.telephones, vec!["+1-800-555-0199"]);

    for role in ["registrant", "administrative", "technical"] {
        let c = contacts.iter().find(|c| c.role == role).unwrap();
        assert_eq!(c.full_name.as_deref(), Some("Alice Admin"));
        assert_eq!(c.organization.as_deref(), Some("Acme, Labs"));
        assert_eq!(
            c.address.as_deref(),
            Some("100 Main St, Suite 200, Austin, TX")
        );
        assert_eq!(c.emails, vec!["alice@acme.example"]);
        assert_eq!(c.telephones, vec!["+1-512-555-0100"]);
    }
}

#[test]
fn rdap_adr_array_fallback_and_top_level_entities_array() {
    let val = json!([
        {
            "roles": ["technical"],
            "vcardArray": ["vcard", [
                ["adr", {}, "text", ["", "", ["10 Way", "Floor 3"], "Berlin", "", "10115", "DE"]]
            ]]
        },
        {
            "roles": ["registrant"],
            "vcardArray": ["vcard", []]
        }
    ]);
    let contacts = extract_rdap_contacts(&val);
    assert_eq!(contacts.len(), 1);
    assert_eq!(contacts[0].role, "technical");
    assert_eq!(
        contacts[0].address.as_deref(),
        Some("10 Way, Floor 3, Berlin, 10115, DE")
    );
}

#[test]
fn rdap_missing_or_empty_entities_returns_empty() {
    assert!(extract_rdap_contacts(&json!({})).is_empty());
    assert!(extract_rdap_contacts(&json!({"entities": []})).is_empty());
    assert!(extract_rdap_contacts(&json!({"entities": [{"roles": ["registrar"]}]})).is_empty());
}

// ============================================================================
// 8. Extended global E.164, MX, HTML, and RDAP edge-case matrices
// ============================================================================

macro_rules! e164_global_ext_tests {
    ($($name:ident => $raw:expr, $cc:expr, $expected:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_eq!(normalize_e164($raw, $cc).as_deref(), $expected);
            }
        )*
    };
}

e164_global_ext_tests! {
    e164_kr_seoul => "+82 2-1234-5678", None, Some("+82212345678");
    e164_nl_amsterdam => "+31 20 123 4567", None, Some("+31201234567");
    e164_se_stockholm => "+46 8 123 456 78", None, Some("+46812345678");
    e164_ch_zurich => "+41 44 668 18 00", None, Some("+41446681800");
    e164_ca_toronto => "+1 416-555-0199", None, Some("+14165550199");
    e164_nz_auckland => "+64 9 123 4567", None, Some("+6491234567");
    e164_mx_cdmx => "+52 55 1234 5678", None, Some("+525512345678");
    e164_za_jhb => "+27 11 123 4567", None, Some("+27111234567");
    e164_es_madrid => "+34 91 123 45 67", None, Some("+34911234567");
    e164_it_rome => "+39 06 1234 5678", None, Some("+390612345678");
    e164_pl_warsaw => "+48 22 123 45 67", None, Some("+48221234567");
    e164_tr_istanbul => "+90 212 123 45 67", None, Some("+902121234567");
    e164_id_jakarta => "+62 21 1234 5678", None, Some("+622112345678");
    e164_th_bangkok => "+66 2 123 4567", None, Some("+6621234567");
    e164_vn_hanoi => "+84 24 1234 5678", None, Some("+842412345678");
    e164_ae_dubai => "+971 4 123 4567", None, Some("+97141234567");
    e164_il_tlv => "+972 3 123 4567", None, Some("+97231234567");
    e164_eg_cairo => "+20 2 1234 5678", None, Some("+20212345678");
    e164_ng_lagos => "+234 1 123 4567", None, Some("+23411234567");
    e164_ar_ba => "+54 11 1234-5678", None, Some("+541112345678");
    e164_cl_santiago => "+56 2 2123 4567", None, Some("+56221234567");
    e164_co_bogota => "+57 1 123 4567", None, Some("+5711234567");
    e164_trunk_fr => "01 42 68 53 00", Some("33"), Some("+33142685300");
    e164_trunk_nl => "020 123 4567", Some("+31"), Some("+31201234567");
    e164_trunk_ch => "044 668 18 00", Some("+41"), Some("+41446681800");
    e164_trunk_se => "08 123 456 78", Some("46"), Some("+46812345678");
    e164_trunk_nz => "09 123 4567", Some("+64"), Some("+6491234567");
    e164_trunk_za => "011 123 4567", Some("+27"), Some("+27111234567");
    e164_idd_00_fr => "00 33 1 42 68 53 00", None, Some("+33142685300");
    e164_idd_00_jp => "0081312345678", None, Some("+81312345678");
    e164_idd_00_in => "00919876543210", None, Some("+919876543210");
    e164_ext_on_national_us => "(415) 555-2671 ext 99", Some("1"), Some("+14155552671");
    e164_ext_on_tel_scheme => "tel:+49 30 901820;extension=42", None, Some("+4930901820");
    e164_no_plus_no_cc_valid_digits => "14155552671", None, Some("+14155552671");
    e164_too_short_5_with_no_cc => "12345", None, None;
    e164_too_short_6_no_plus => "123456", None, None;
}

macro_rules! mx_priority_and_order_tests {
    ($($name:ident => [$($mx:expr),*], $expected:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let hosts: Vec<String> = vec![$($mx.to_owned()),*];
                assert_eq!(classify_mx_provider(&hosts), $expected);
            }
        )*
    };
}

mx_priority_and_order_tests! {
    mx_case_google_upper => ["10 ASPMX.L.GOOGLE.COM."], MxProviderHint::GoogleWorkspace;
    mx_case_ms365_upper => ["5 CONTOSO-COM.MAIL.PROTECTION.OUTLOOK.COM."], MxProviderHint::Microsoft365;
    mx_case_proton_upper => ["10 MAIL.PROTONMAIL.CH."], MxProviderHint::Proton;
    mx_case_fastmail_upper => ["20 IN1-SMTP.MESSAGINGENGINE.COM."], MxProviderHint::Fastmail;
    mx_case_zoho_upper => ["10 MX.ZOHO.COM."], MxProviderHint::Zoho;
    mx_case_cf_upper => ["15 ROUTE2.MX.CLOUDFLARE.NET."], MxProviderHint::CloudflareEmailRouting;
    mx_prio_100_google => ["100 smtp.google.com"], MxProviderHint::GoogleWorkspace;
    mx_fallback_finds_second_provider => ["10 mx1.custom-relay.example.", "20 mail.proton.me"], MxProviderHint::Proton;
}

macro_rules! schema_type_html_tests {
    ($($name:ident => $schema_type:expr, $expected_role:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let html = format!(
                    r#"<script type="application/ld+json">{{"@type":"{}","email":"contact@example.com"}}</script>"#,
                    $schema_type
                );
                let recs = extract_public_contacts_from_html(&html, "https://example.com/");
                assert_eq!(recs.len(), 1);
                assert_eq!(recs[0].kind, "email");
                assert_eq!(recs[0].value, "contact@example.com");
                assert_eq!(recs[0].role.as_deref(), Some($expected_role));
            }
        )*
    };
}

schema_type_html_tests! {
    jsonld_type_organization => "Organization", "organization";
    jsonld_type_corporation => "Corporation", "organization";
    jsonld_type_local_business => "LocalBusiness", "organization";
    jsonld_type_ngo => "NGO", "organization";
    jsonld_type_contact_point => "ContactPoint", "organization";
    jsonld_type_person => "Person", "person";
}

macro_rules! rdap_role_single_tests {
    ($($name:ident => $role:expr;)*) => {
        $(
            #[test]
            fn $name() {
                let val = json!({
                    "entities": [{
                        "handle": "H-1",
                        "roles": [$role],
                        "vcardArray": ["vcard", [
                            ["fn", {}, "text", "Role Owner"],
                            ["email", {}, "text", "mailto:owner@example.com"],
                            ["tel", {}, "uri", "tel:+1-555-010-2000"]
                        ]]
                    }]
                });
                let contacts = extract_rdap_contacts(&val);
                assert_eq!(contacts.len(), 1);
                assert_eq!(contacts[0].role, $role);
                assert_eq!(contacts[0].emails, vec!["owner@example.com"]);
                assert_eq!(contacts[0].telephones, vec!["+1-555-010-2000"]);
            }
        )*
    };
}

rdap_role_single_tests! {
    rdap_single_role_registrant => "registrant";
    rdap_single_role_administrative => "administrative";
    rdap_single_role_technical => "technical";
    rdap_single_role_abuse => "abuse";
}
