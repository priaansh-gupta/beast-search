#![no_main]

use bs_core::url_norm::{canonicalize_url, host_key, normalize_url_strip_tracking, same_host};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };

    if let Some(canon) = canonicalize_url(input, false) {
        // Canonicalization should be idempotent.
        assert_eq!(
            canonicalize_url(&canon, false).as_deref(),
            Some(canon.as_str())
        );
        assert!(same_host(input, &canon));
    }

    let _ = canonicalize_url(input, true);

    if let Some(norm) = normalize_url_strip_tracking(input) {
        assert_eq!(
            normalize_url_strip_tracking(&norm).as_deref(),
            Some(norm.as_str())
        );
    }

    let _ = host_key(input);

    if let Some((a, b)) = input.split_once('\n') {
        let _ = same_host(a, b);
    }
});
