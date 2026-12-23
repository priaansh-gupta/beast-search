#![forbid(unsafe_code)]
//! Deterministic std-only micro-benchmark harness for `bs-extract`.
//!
//! Avoids extra benchmark dependencies while reporting repeatable timings for
//! Markdown extraction, `parse_money`, and Schema.org JSON-LD product parsing.

use std::time::Instant;

use bs_core::traits::{ExtractOptions, Extractor};
use bs_extract::BeastExtractor;
use bs_extract::commerce::{extract_json_ld_products, parse_money};

const SAMPLE_HTML: &str = r#"<!doctype html>
<html>
<head><title>Beast Search Benchmark Page</title></head>
<body>
  <nav><a href="/">Home</a><a href="/about">About</a></nav>
  <main>
    <h1>Deterministic Extraction Harness</h1>
    <p>Paragraph with <b>bold</b>, <i>italic</i>, and a <a href="/docs">documentation link</a>.</p>
    <table>
      <tr><th>Plan</th><th>Price</th></tr>
      <tr><td>Free</td><td>$0.00</td></tr>
      <tr><td>Pro</td><td>€49,90</td></tr>
    </table>
    <pre><code>let x = 42;</code></pre>
  </main>
  <footer>Copyright Example Corp</footer>
</body>
</html>"#;

const SAMPLE_JSON_LD_HTML: &str = r#"<!doctype html>
<html><head>
<script type="application/ld+json">
{
  "@context": "https://schema.org",
  "@type": "Product",
  "name": "Mechanical Keyboard",
  "brand": {"@type": "Brand", "name": "KeyCo"},
  "sku": "KC-100",
  "offers": {
    "@type": "Offer",
    "price": "129.99",
    "priceCurrency": "USD",
    "availability": "https://schema.org/InStock",
    "itemCondition": "https://schema.org/NewCondition"
  }
}
</script>
</head><body><main><p>Product</p></main></body></html>"#;

const MONEY_SAMPLES: &[&str] = &[
    "$1,299.99",
    "€49,50",
    "1.299,50 EUR",
    "USD 29.99",
    "₹2,499.00",
    "£19.95",
    "¥3500",
    "C$89.00",
    "not a price",
    "-12.50",
];

fn main() {
    let iters: u32 = if cfg!(debug_assertions) { 10 } else { 1_000 };
    let extractor = BeastExtractor::new();
    let options = ExtractOptions::markdown("https://bench.example/");
    let mut scratch = String::with_capacity(1024);

    // Warm-up
    let page = extractor
        .extract_into(SAMPLE_HTML.as_bytes(), &options, &mut scratch)
        .expect("extract sample HTML");
    assert_eq!(page.title, "Beast Search Benchmark Page");

    let start = Instant::now();
    for _ in 0..iters {
        let out = extractor
            .extract_into(SAMPLE_HTML.as_bytes(), &options, &mut scratch)
            .expect("extract sample HTML");
        std::hint::black_box(out.text.len());
    }
    let extract_ms = (start.elapsed().as_secs_f64() * 1000.0) / f64::from(iters);
    println!("extract_into (markdown): avg = {extract_ms:.4} ms over {iters} runs");

    let start = Instant::now();
    let mut parsed_count = 0usize;
    for _ in 0..iters {
        for sample in MONEY_SAMPLES {
            if parse_money(sample, Some("USD")).is_some() {
                parsed_count += 1;
            }
        }
    }
    std::hint::black_box(parsed_count);
    let money_us = (start.elapsed().as_secs_f64() * 1_000_000.0)
        / f64::from(iters * u32::try_from(MONEY_SAMPLES.len()).expect("len fits u32"));
    println!("parse_money: avg = {money_us:.3} us/call over {iters} batches");

    let start = Instant::now();
    for _ in 0..iters {
        let offers = extract_json_ld_products(SAMPLE_JSON_LD_HTML, "https://bench.example/item");
        std::hint::black_box(offers.len());
    }
    let json_ld_ms = (start.elapsed().as_secs_f64() * 1000.0) / f64::from(iters);
    println!("extract_json_ld_products: avg = {json_ld_ms:.4} ms over {iters} runs");
}
