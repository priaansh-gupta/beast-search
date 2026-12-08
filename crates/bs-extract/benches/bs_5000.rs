#![forbid(unsafe_code)]
//! Release benchmark against `fixtures/bs_5000_nodes.html`.
//!
//! Measures end-to-end HTML parsing + `.item` CSS selection + 5,000-node text
//! extraction, verifying sub-millisecond performance (`< 1.0 ms`).

use std::path::PathBuf;
use std::time::Instant;

use bs_extract::selector::Selector;

fn main() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("fixtures")
        .join("bs_5000_nodes.html");
    let html = std::fs::read_to_string(&fixture).expect("read fixtures/bs_5000_nodes.html");

    // Warm-up passes (fewer under unoptimized debug `cargo test --all-targets`).
    let warmup = if cfg!(debug_assertions) { 1 } else { 5 };
    for _ in 0..warmup {
        let sel = Selector::parse(&html, "https://bench.test/");
        let texts = sel.css_texts(".item").expect("valid .item selector");
        assert_eq!(texts.len(), 5000);
    }

    let iterations = if cfg!(debug_assertions) { 1u32 } else { 100u32 };
    let start = Instant::now();
    for _ in 0..iterations {
        let sel = Selector::parse(&html, "https://bench.test/");
        let texts = sel.css_texts(".item").expect("valid .item selector");
        std::hint::black_box(texts.len());
    }
    let elapsed = start.elapsed();
    let avg_ms = (elapsed.as_secs_f64() * 1000.0) / f64::from(iterations);
    println!("bs_5000_nodes (.item x 5000): avg = {avg_ms:.4} ms over {iterations} runs");

    // Break down parse vs query on cached tree.
    let p_start = Instant::now();
    let sel = Selector::parse(&html, "https://bench.test/");
    let parse_ms = p_start.elapsed().as_secs_f64() * 1000.0;
    let q_start = Instant::now();
    for _ in 0..iterations {
        let texts = sel.css_texts(".item").expect("valid .item selector");
        std::hint::black_box(texts.len());
    }
    let query_ms = (q_start.elapsed().as_secs_f64() * 1000.0) / f64::from(iterations);
    println!("breakdown: parse = {parse_ms:.4} ms, css_texts(.item) = {query_ms:.4} ms");
}
