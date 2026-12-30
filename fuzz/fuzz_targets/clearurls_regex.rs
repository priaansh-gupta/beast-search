#![no_main]

use bs_core::url_norm::{
    MAX_BOUNDED_URL_LEN, canonicalize_url, is_crawl_trap, strip_tracking_params_bounded,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };

    if let Some(canon) = canonicalize_url(input, false) {
        assert_eq!(
            canonicalize_url(&canon, false).as_deref(),
            Some(canon.as_str())
        );
    }
    let _ = canonicalize_url(input, true);

    let trapped = is_crawl_trap(input);
    if input.trim().is_empty() {
        assert!(trapped);
    }

    let cleaned = strip_tracking_params_bounded(input, &["pk_*", "mtm_*", "ref"]);
    assert!(cleaned.len() <= MAX_BOUNDED_URL_LEN);

    if let Some((raw_url, rules_line)) = input.split_once('\n') {
        let extra: Vec<&str> = rules_line
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let cleaned_extra = strip_tracking_params_bounded(raw_url, &extra);
        assert!(cleaned_extra.len() <= MAX_BOUNDED_URL_LEN);
    }
});
