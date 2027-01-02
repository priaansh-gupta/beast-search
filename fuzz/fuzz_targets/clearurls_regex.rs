#![no_main]

use bs_core::url_norm::MAX_BOUNDED_URL_LEN;
use bs_crawl::clearurls::{ClearUrlsRuleset, MAX_RULESET_BYTES};
use libfuzzer_sys::fuzz_target;

const SAMPLE_RULESET: &[u8] = br#"{
    "providers": {
        "globalRules": {
            "rules": ["utm_.*", "fbclid", "gclid"],
            "referralMarketing": ["ref", "mc_.*"],
            "redirections": ["^https?://example\\.com/redirect\\?u=(.*)$"],
            "forceRedirection": true
        },
        "example.com": {
            "urlPattern": "^https?://example\\.com",
            "rules": ["pk_.*", "tracking_id"]
        }
    }
}"#;

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_RULESET_BYTES {
        assert!(ClearUrlsRuleset::from_runtime_json(data).is_err());
        return;
    }

    if let Ok(ruleset) = ClearUrlsRuleset::from_runtime_json(data) {
        assert!(ruleset.redirections_disabled());
        assert!(ruleset.stats().redirections_disabled);
        let cleaned = ruleset.clean_url("https://example.com/item?utm_source=test&pk_kwd=foo&q=ok");
        assert!(cleaned.chars().count() <= MAX_BOUNDED_URL_LEN);
    }

    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };

    if let Ok(ruleset) = ClearUrlsRuleset::from_runtime_json(SAMPLE_RULESET) {
        assert!(ruleset.redirections_disabled());
        let cleaned = ruleset.clean_url(input);
        assert!(cleaned.chars().count() <= MAX_BOUNDED_URL_LEN);
    }

    if let Some((rules_json, raw_url)) = input.split_once('\n')
        && let Ok(ruleset) = ClearUrlsRuleset::from_runtime_json(rules_json.as_bytes())
    {
        assert!(ruleset.redirections_disabled());
        let cleaned = ruleset.clean_url(raw_url);
        assert!(cleaned.chars().count() <= MAX_BOUNDED_URL_LEN);
    }
});
