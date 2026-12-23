#![no_main]

use bs_core::traits::{ExtractOptions, Extractor};
use bs_extract::BeastExtractor;
use bs_extract::commerce::extract_json_ld_products;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let extractor = BeastExtractor::new();
    let options = ExtractOptions::markdown("https://example.com/");
    let mut scratch = String::new();

    let _ = extractor.extract_into(data, &options, &mut scratch);

    if let Ok(html) = std::str::from_utf8(data) {
        let _ = extract_json_ld_products(html, "https://example.com/product");
    }
});
