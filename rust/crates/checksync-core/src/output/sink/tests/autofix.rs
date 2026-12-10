//! Tests of the sink fixing tags, which `--update-tags` asks for.

use std::fs;
use std::path::{Path, PathBuf};

use super::{annotate_with, folder, logger, options, run, streams, unfixable};
use crate::errors::{ErrorCode, ErrorDetails, ErrorLocation, FixAction};
use crate::exit_code::ExitCode;
use crate::options::{AutoFix, Options};
use crate::output::{Format, Logger, OutputSink, SinkError};
use crate::types::RootMarkerError;

fn fixing() -> Options {
    Options {
        auto_fix: AutoFix::On,
        ..options()
    }
}

fn dry_run() -> Options {
    Options {
        auto_fix: AutoFix::DryRun,
        ..options()
    }
}

/// An out-of-date checksum on line 1, whose declaration is `// old`.
fn stale() -> ErrorDetails {
    ErrorDetails {
        marker_id: Some("x".to_owned()),
        reason: "Changed".to_owned(),
        code: ErrorCode::MismatchedChecksum,
        location: Some(ErrorLocation::at_line(1)),
        fix: Some(FixAction::Replace {
            line: 1,
            text: "// new".to_owned(),
            description: "Updated it. From old to new".to_owned(),
            declaration: "// old".to_owned(),
        }),
    }
}

/// Creates a folder holding `a.js`, whose first line is the declaration [`stale`] fixes.
fn stale_file() -> (tempfile::TempDir, PathBuf) {
    let dir = folder(&[""]);
    let file = dir.path().join("a.js");
    fs::write(&file, "// old\ncode\n").unwrap();
    (dir, file)
}

#[test]
fn fixes_a_file_whose_problems_can_all_be_fixed() {
    // Arrange
    let (dir, file) = stale_file();

    // Act
    run(dir.path(), &fixing(), &[(file.clone(), vec![stale()])]);

    // Assert
    assert_eq!(fs::read_to_string(&file).unwrap(), "// new\ncode\n");
}

#[test]
fn writes_each_fix_instead_of_the_problem() {
    // Arrange
    let (dir, file) = stale_file();

    // Act
    let ((out, _), _) = run(dir.path(), &fixing(), &[(file, vec![stale()])]);

    // Assert
    assert_eq!(
        out,
        "Fix      a.js:1\nUpdated it\nFrom old to new\n\nInfo     Fixed issues in 1 file(s)\n\
         🎉  Everything is in sync!\n"
    );
}

#[test]
fn writes_each_line_it_deletes() {
    // Arrange
    let (dir, file) = stale_file();
    let error = ErrorDetails {
        fix: Some(FixAction::Delete {
            line: 1,
            description: "Removed it".to_owned(),
            declaration: "// old".to_owned(),
        }),
        ..stale()
    };

    // Act
    let ((out, _), _) = run(dir.path(), &fixing(), &[(file, vec![error])]);

    // Assert
    assert!(out.starts_with("Fix      a.js:1\nRemoved it\n\n"));
}

#[test]
fn exits_successfully_after_fixing() {
    // Arrange
    let (dir, file) = stale_file();

    // Act
    let (_, code) = run(dir.path(), &fixing(), &[(file, vec![stale()])]);

    // Assert
    assert_eq!(code, ExitCode::Success);
}

#[test]
fn leaves_a_file_with_a_problem_that_cannot_be_fixed() {
    // Arrange
    let (dir, file) = stale_file();
    let errors = vec![stale(), unfixable("Bad tag", Some(2))];

    // Act
    run(dir.path(), &fixing(), &[(file.clone(), errors)]);

    // Assert
    assert_eq!(fs::read_to_string(&file).unwrap(), "// old\ncode\n");
}

#[test]
fn says_tags_could_not_all_be_updated_when_a_problem_cannot_be_fixed() {
    // Arrange
    let (dir, file) = stale_file();
    let errors = vec![stale(), unfixable("Bad tag", Some(2))];

    // Act
    let ((out, err), _) = run(dir.path(), &fixing(), &[(file, errors)]);

    // Assert
    assert_eq!(
        (out, err),
        (
            "Info     Fixed issues in 1 file(s)\n\n🛑  Could not update all tags due to unfixable \
             errors. Fix the errors in these files and try again.\n  a.js\n"
                .to_owned(),
            "Error    a.js:2\nBad tag\n\n".to_owned()
        )
    );
}

#[test]
fn still_exits_with_parse_errors_when_a_problem_cannot_be_fixed() {
    // Arrange
    let (dir, file) = stale_file();
    let errors = vec![stale(), unfixable("Bad tag", Some(2))];

    // Act
    let (_, code) = run(dir.path(), &fixing(), &[(file, errors)]);

    // Assert
    assert_eq!(code, ExitCode::ParseErrors);
}

#[test]
fn says_tags_could_not_all_be_updated_in_json() {
    // Arrange
    let (dir, file) = stale_file();
    let options = Options {
        json: true,
        ..fixing()
    };
    let errors = vec![unfixable("Bad tag", Some(2))];

    // Act
    let ((_, err), _) = run(dir.path(), &options, &[(file, errors)]);

    // Assert
    assert_eq!(
        err,
        "Error    🛑  Could not update all tags due to unfixable errors. Fix the errors and try \
         again.\n"
    );
}

#[test]
fn still_fixes_a_file_whose_check_stopped_at_a_missing_root() {
    // Arrange
    let (dir, file) = stale_file();
    let failure = RootMarkerError::NotFound {
        marker: "m".to_owned(),
        from: PathBuf::from("/x"),
    };
    let options = fixing();
    let mut log = logger();
    let mut sink = OutputSink::new(&options, dir.path(), "checksync", &mut log);

    // Act
    sink.add_file(&file, &[stale()], Some(&failure)).unwrap();

    // Assert
    assert_eq!(fs::read_to_string(&file).unwrap(), "// new\ncode\n");
}

#[test]
fn changes_nothing_for_a_dry_run() {
    // Arrange
    let (dir, file) = stale_file();

    // Act
    run(dir.path(), &dry_run(), &[(file.clone(), vec![stale()])]);

    // Assert
    assert_eq!(fs::read_to_string(&file).unwrap(), "// old\ncode\n");
}

#[test]
fn writes_the_fixes_a_dry_run_would_make_and_the_command_that_makes_them() {
    // Arrange
    let (dir, file) = stale_file();

    // Act
    let ((out, _), _) = run(dir.path(), &dry_run(), &[(file, vec![stale()])]);

    // Assert
    assert_eq!(
        out,
        "Fix      a.js:1\nUpdated it\nFrom old to new\n\n\n1 file(s) would have been fixed.\n\
         To fix, run:\n  checksync -u a.js\n🎉  Everything is in sync!\n"
    );
}

#[test]
fn says_when_it_starts_fixing_a_file_when_verbose() {
    // Arrange
    let (dir, file) = stale_file();
    let options = fixing();
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), true);
    let mut sink = OutputSink::new(&options, dir.path(), "checksync", &mut log);

    // Act
    sink.add_file(&file, &[stale()], None).unwrap();
    drop(sink);

    // Assert
    assert!(
        streams(log)
            .0
            .starts_with("Verbose  a.js\nFile has errors; applying auto-fix\n")
    );
}

#[test]
fn does_not_annotate_a_problem_it_fixes() {
    // Arrange
    let (_dir, root) = super::real_folder();
    let file = root.join("a.js");
    fs::write(&file, "// old\n").unwrap();

    // Act
    let result = annotate_with(&root, &fixing(), &[(file, vec![stale()])]);

    // Assert
    assert_eq!(result, "Fix      a.js:1\nUpdated it\nFrom old to new\n\n");
}

/// Adds `file` with the [`stale`] problem to a sink that fixes tags, and returns the result.
fn add_unfixable_file(cwd: &Path, file: &Path) -> Result<(), SinkError> {
    let options = fixing();
    let mut log = logger();
    let mut sink = OutputSink::new(&options, cwd, "checksync", &mut log);
    sink.add_file(file, &[stale()], None)
}

#[test]
fn fails_when_a_file_cannot_be_fixed() {
    // Arrange
    let dir = folder(&[""]);
    let missing = dir.path().join("missing.js");
    let detail = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&missing)
        .unwrap_err()
        .to_string();

    // Act
    let result = add_unfixable_file(dir.path(), &missing);

    // Assert
    assert_eq!(
        result.unwrap_err().to_string(),
        format!("Unable to fix missing.js: {detail}")
    );
}

#[test]
fn writes_only_the_report_when_fixing_with_json() {
    // Arrange
    let (dir, file) = stale_file();
    let options = Options {
        json: true,
        ..fixing()
    };
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), true);
    let mut sink = OutputSink::new(&options, dir.path(), "checksync", &mut log);
    sink.add_file(&file, &[stale()], None).unwrap();

    // Act
    let _ = sink.end();

    // Assert
    assert!(serde_json::from_str::<serde_json::Value>(&streams(log).0).is_ok());
}

#[test]
fn still_fixes_a_file_with_json() {
    // Arrange
    let (dir, file) = stale_file();
    let options = Options {
        json: true,
        ..fixing()
    };

    // Act
    run(dir.path(), &options, &[(file.clone(), vec![stale()])]);

    // Assert
    assert_eq!(fs::read_to_string(&file).unwrap(), "// new\ncode\n");
}

/// Reports `a.js` with `errors` as JSON with `options`, and returns the report's `fixed` value.
fn fixed_in_json_report(options: Options, errors: Vec<ErrorDetails>) -> Option<serde_json::Value> {
    let (dir, file) = stale_file();
    let options = Options {
        json: true,
        ..options
    };
    let ((stdout, _), _) = run(dir.path(), &options, &[(file, errors)]);
    let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
    report.get("fixed").cloned()
}

#[test]
fn lists_the_files_fixed_in_json() {
    // Act
    let result = fixed_in_json_report(fixing(), vec![stale()]);

    // Assert
    assert_eq!(result, Some(serde_json::json!(["a.js"])));
}

#[test]
fn does_not_list_a_file_with_a_problem_that_cannot_be_fixed_in_json() {
    // Act
    let result = fixed_in_json_report(fixing(), vec![stale(), unfixable("Broken", None)]);

    // Assert
    assert_eq!(result, Some(serde_json::json!([])));
}

#[test]
fn leaves_out_the_files_fixed_in_json_for_a_dry_run() {
    // Act
    let result = fixed_in_json_report(dry_run(), vec![stale()]);

    // Assert
    assert_eq!(result, None);
}

#[test]
fn leaves_out_the_files_fixed_in_json_when_not_fixing() {
    // Act
    let result = fixed_in_json_report(options(), vec![stale()]);

    // Assert
    assert_eq!(result, None);
}
