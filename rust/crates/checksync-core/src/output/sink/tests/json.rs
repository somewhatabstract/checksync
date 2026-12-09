//! Tests of the sink's JSON report, which `--json` asks for.

use serde_json::{Value, json};

use super::{fixable, folder, logger, options, run, streams, unfixable};
use crate::errors::ErrorCode;
use crate::exit_code::ExitCode;
use crate::options::Options;
use crate::output::OutputSink;
use crate::types::RootMarkerError;

fn json_options() -> Options {
    Options {
        json: true,
        ..options()
    }
}

/// Parses the JSON report that `out`, the standard output, holds.
fn parse(out: &str) -> Value {
    serde_json::from_str(out).unwrap()
}

#[test]
fn writes_nothing_but_the_report_to_standard_output() {
    // Arrange
    let dir = folder(&[""]);
    let error = fixable(ErrorCode::MismatchedChecksum, "Changed", 4);
    let files = [(dir.path().join("a.js"), vec![error])];

    // Act
    let ((out, _), _) = run(dir.path(), &json_options(), &files);

    // Assert
    assert!(serde_json::from_str::<Value>(&out).is_ok());
}

#[test]
fn reports_each_files_errors_by_its_path_from_its_root() {
    // Arrange
    let dir = folder(&["sub"]);
    let error = unfixable("Bad tag", Some(3));
    let files = [(dir.path().join("sub").join("a.js"), vec![error])];

    // Act
    let ((out, _), _) = run(dir.path(), &json_options(), &files);

    // Assert
    assert_eq!(
        parse(&out)["files"],
        json!({"a.js": [{
            "markerID": null,
            "reason": "Bad tag",
            "code": "malformed-start-tag",
            "location": {"line": 3},
        }]})
    );
}

#[test]
fn leaves_out_files_without_errors() {
    // Arrange
    let dir = folder(&[""]);
    let files = [(dir.path().join("a.js"), Vec::new())];

    // Act
    let ((out, _), _) = run(dir.path(), &json_options(), &files);

    // Assert
    assert_eq!(parse(&out)["files"], json!({}));
}

#[test]
fn gives_the_command_that_fixes_the_fixable_files() {
    // Arrange
    let dir = folder(&[""]);
    let error = fixable(ErrorCode::MismatchedChecksum, "Changed", 4);
    let files = [(dir.path().join("a.js"), vec![error])];

    // Act
    let ((out, _), _) = run(dir.path(), &json_options(), &files);

    // Assert
    assert_eq!(parse(&out)["launchString"], "checksync -u a.js");
}

#[test]
fn writes_nothing_to_standard_error_without_unfixable_errors() {
    // Arrange
    let dir = folder(&[""]);
    let error = fixable(ErrorCode::MismatchedChecksum, "Changed", 4);
    let files = [(dir.path().join("a.js"), vec![error])];

    // Act
    let ((_, err), _) = run(dir.path(), &json_options(), &files);

    // Assert
    assert_eq!(err, "");
}

#[test]
fn writes_an_error_for_unfixable_errors() {
    // Arrange
    let dir = folder(&[""]);
    let files = [(dir.path().join("a.js"), vec![unfixable("Bad tag", Some(3))])];

    // Act
    let ((_, err), _) = run(dir.path(), &json_options(), &files);

    // Assert
    assert_eq!(
        err,
        "Error    🛑  Unfixable errors found. Fix the errors and try again.\n"
    );
}

#[test]
fn still_writes_the_failure_that_stopped_a_file() {
    // Arrange
    let dir = folder(&[]);
    let options = json_options();
    let mut log = logger();
    let mut sink = OutputSink::new(&options, dir.path(), "checksync", &mut log);
    let failure = RootMarkerError::NotFound {
        marker: "package.json".to_owned(),
        from: dir.path().join("a.js"),
    };

    // Act
    sink.add_file(&dir.path().join("a.js"), &[], Some(&failure))
        .unwrap();
    drop(sink);

    // Assert
    assert!(
        streams(log)
            .1
            .starts_with("Error    a.js update encountered error: Error: ")
    );
}

#[test]
fn exits_with_parse_errors_for_unfixable_errors() {
    // Arrange
    let dir = folder(&[""]);
    let files = [(dir.path().join("a.js"), vec![unfixable("Bad tag", Some(3))])];

    // Act
    let (_, code) = run(dir.path(), &json_options(), &files);

    // Assert
    assert_eq!(code, ExitCode::ParseErrors);
}

#[test]
fn exits_with_desynchronized_blocks_for_fixable_errors() {
    // Arrange
    let dir = folder(&[""]);
    let error = fixable(ErrorCode::MismatchedChecksum, "Changed", 4);
    let files = [(dir.path().join("a.js"), vec![error])];

    // Act
    let (_, code) = run(dir.path(), &json_options(), &files);

    // Assert
    assert_eq!(code, ExitCode::DesynchronizedBlocks);
}

#[test]
fn exits_with_success_and_no_message_when_in_sync() {
    // Arrange
    let dir = folder(&[""]);
    let files = [(dir.path().join("a.js"), Vec::new())];

    // Act
    let result = run(dir.path(), &json_options(), &files);

    // Assert
    assert_eq!(
        (parse(&result.0.0)["files"].clone(), result.0.1, result.1),
        (json!({}), String::new(), ExitCode::Success)
    );
}
