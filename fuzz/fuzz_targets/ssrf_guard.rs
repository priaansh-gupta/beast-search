#![no_main]

use bs_core::ssrf::{
    is_public_ip, parse_ip_str, redact_url, resolve_and_validate_redirect,
    validate_public_http_url, validate_url,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };

    let _ = redact_url(input);

    if let Some(ip) = parse_ip_str(input) {
        let _ = is_public_ip(ip);
    }

    if let Ok(validated) = validate_url(input) {
        assert!(matches!(validated.url.scheme(), "http" | "https"));
        if let Some(ip) = validated.literal_ip {
            assert!(is_public_ip(ip));
        }
    }

    if let Ok(validated) = validate_public_http_url(input) {
        assert!(matches!(validated.url.scheme(), "http" | "https"));
        assert!(validated.url.username().is_empty());
        assert!(validated.url.password().is_none());
        if let Some(ip) = validated.literal_ip {
            assert!(is_public_ip(ip));
        }
    }

    if let Some((base, location)) = input.split_once('\n') {
        let _ = resolve_and_validate_redirect(base, location);
    }
});
