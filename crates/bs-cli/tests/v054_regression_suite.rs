//! Regression tests for `v0.5.4` bug fixes.

use bs_cli::cli::{error_exit_code, format_cli_error};

#[tokio::test]
async fn run_search_with_engines_rejects_unknown_engine_with_did_you_mean() {
    let err =
        bs_cli::wire::run_search_with_engines("rust", 5, &["wikipeida".to_string()], true, false)
            .await
            .expect_err("unknown engine must return INVALID_ENGINE error");

    assert_eq!(error_exit_code(&err), 2);
    let json = format_cli_error(&err, true);
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid error JSON");
    assert_eq!(parsed["error"]["code"], "INVALID_ENGINE");
    assert_eq!(parsed["error"]["field"], "engines");
    assert_eq!(parsed["exit_code"], 2);
    let suggestions = parsed["error"]["did_you_mean"]
        .as_array()
        .expect("did_you_mean suggestions");
    assert!(
        suggestions.iter().any(|v| v == "wikipedia"),
        "expected 'wikipedia' in did_you_mean: {suggestions:?}"
    );
}

#[tokio::test]
async fn search_rejects_empty_or_whitespace_engines_flag() {
    use clap::Parser;

    for raw in ["", "   ", " , , "] {
        let cli = bs_cli::cli::Cli::try_parse_from(["bs", "search", "rust", "--engines", raw])
            .expect("CLI parses empty --engines string");
        let err = bs_cli::cli::dispatch(cli)
            .await
            .expect_err("empty --engines must return INVALID_ENGINE");

        assert_eq!(error_exit_code(&err), 2);
        let json = format_cli_error(&err, true);
        let parsed: serde_json::Value = serde_json::from_str(&json).expect("valid error JSON");
        assert_eq!(parsed["error"]["code"], "INVALID_ENGINE");
        assert_eq!(parsed["error"]["field"], "engines");
        assert_eq!(parsed["exit_code"], 2);
    }
}
