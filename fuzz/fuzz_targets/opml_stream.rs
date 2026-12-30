#![no_main]

use bs_social::news_feeds::{MAX_FEEDS_PER_QUERY, parse_opml_bounded};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };

    if let Ok(result) = parse_opml_bounded(input) {
        assert!(result.feeds.len() <= MAX_FEEDS_PER_QUERY);
        if let Some(cap) = result.truncated_feed_cap {
            assert_eq!(cap, MAX_FEEDS_PER_QUERY);
            assert_eq!(result.feeds.len(), MAX_FEEDS_PER_QUERY);
        }
        for feed in &result.feeds {
            let lower = feed.url.trim().to_ascii_lowercase();
            assert!(
                lower.starts_with("http://") || lower.starts_with("https://"),
                "unexpected non-http(s) OPML feed URL: {}",
                feed.url
            );
            assert!(!feed.title.is_empty());
        }
    }
});
