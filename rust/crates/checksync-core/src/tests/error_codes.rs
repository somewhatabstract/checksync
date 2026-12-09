//! Checks that the Rust error codes match checksync's JavaScript ones.

use crate::errors::ErrorCode;

/// The JavaScript `ErrorCode` enum, which the published output uses.
const JS_ERROR_CODES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../src/error-codes.ts"
));

/// Pulls the string value out of each `name = "value",` line of the enum.
fn js_codes() -> Vec<&'static str> {
    JS_ERROR_CODES
        .lines()
        .filter_map(|line| line.split_once("= \""))
        .filter_map(|(_, rest)| rest.split_once('"'))
        .map(|(code, _)| code)
        .collect()
}

#[test]
fn error_codes_match_javascript() {
    let rust: Vec<&str> = ErrorCode::ALL.iter().map(|code| code.as_str()).collect();

    let js = js_codes();

    assert!(!js.is_empty(), "found no codes in error-codes.ts");
    assert_eq!(rust, js);
}
