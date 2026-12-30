#![no_main]

use bs_mcp::batch::{BatchRequest, parse_batch_request, project_json_output};
use libfuzzer_sys::fuzz_target;
use serde_json::{Map, Value};

fuzz_target!(|data: &[u8]| {
    let Ok(input) = std::str::from_utf8(data) else {
        return;
    };

    if let Ok(map) = serde_json::from_str::<Map<String, Value>>(input) {
        let _ = parse_batch_request(&map);
    }

    let _ = serde_json::from_str::<BatchRequest>(input);

    let default_selectors = vec![
        "items.title".to_string(),
        "items[].url".to_string(),
        "a.b.c".to_string(),
    ];
    let _ = project_json_output(input, &default_selectors);

    if let Some((selector_line, payload)) = input.split_once('\n') {
        let selectors: Vec<String> = selector_line
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        if !selectors.is_empty() {
            let _ = project_json_output(payload, &selectors);
        }
    }
});
