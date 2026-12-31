use std::fs;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{DifferentRootsError, OutputSink, SinkError, js_sorted};
use crate::errors::{ErrorCode, ErrorDetails, ErrorLocation, FixAction};
use crate::exit_code::ExitCode;
use crate::marker_cache::real_path;
use crate::options::{AutoFix, Options};
use crate::output::{Format, Logger};
use crate::progress::Progress;
use crate::types::RootMarkerError;

mod autofix;
mod json;

type TestLogger = Logger<Vec<u8>, Vec<u8>>;

fn options() -> Options {
    Options {
        include_globs: Vec::new(),
        exclude_globs: Vec::new(),
        ignore_files: Vec::new(),
        comments: vec!["//".to_owned(), "#".to_owned(), "{/*".to_owned()],
        allow_empty_tags: false,
        root_marker: None,
        root: None,
        migration: None,
        json: false,
        auto_fix: AutoFix::Off,
        output_cache: None,
        progress: Progress::Auto,
    }
}

fn logger() -> TestLogger {
    Logger::new(Vec::new(), Vec::new(), Format::new(false), false)
}

fn streams(logger: TestLogger) -> (String, String) {
    let (out, err) = logger.into_streams();
    (
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

/// Creates a folder with a `package.json` in each of `roots`; `""` is the folder itself.
fn folder(roots: &[&str]) -> TempDir {
    let dir = TempDir::new().unwrap();
    for root in roots {
        let root = dir.path().join(root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("package.json"), "{}").unwrap();
    }
    dir
}

fn unfixable(reason: &str, line: Option<usize>) -> ErrorDetails {
    ErrorDetails {
        marker_id: None,
        reason: reason.to_owned(),
        code: ErrorCode::MalformedStartTag,
        location: line.map(ErrorLocation::at_line),
        fix: None,
    }
}

fn fixable(code: ErrorCode, reason: &str, line: usize) -> ErrorDetails {
    ErrorDetails {
        marker_id: Some("x".to_owned()),
        reason: reason.to_owned(),
        code,
        location: Some(ErrorLocation::at_line(1)),
        fix: Some(FixAction::Replace {
            line,
            text: String::new(),
            description: String::new(),
            declaration: String::new(),
        }),
    }
}

fn deletable(reason: &str, line: usize) -> ErrorDetails {
    ErrorDetails {
        fix: Some(FixAction::Delete {
            line,
            description: String::new(),
            declaration: String::new(),
        }),
        ..fixable(ErrorCode::DuplicateTarget, reason, line)
    }
}

/// Reports `files` with their errors and returns what was written, without the summary.
fn report(
    cwd: &Path,
    options: &Options,
    files: &[(PathBuf, Vec<ErrorDetails>)],
) -> (String, String) {
    let mut log = logger();
    let mut sink = OutputSink::new(options, cwd, "checksync", &mut log);
    for (file, errors) in files {
        sink.add_file(file, errors, None).unwrap();
    }
    drop(sink);
    streams(log)
}

/// Reports `files` with their errors, ends, and returns what was written and the exit code.
fn run(
    cwd: &Path,
    options: &Options,
    files: &[(PathBuf, Vec<ErrorDetails>)],
) -> ((String, String), ExitCode) {
    let mut log = logger();
    let mut sink = OutputSink::new(options, cwd, "checksync", &mut log);
    for (file, errors) in files {
        sink.add_file(file, errors, None).unwrap();
    }
    let code = sink.end();
    (streams(log), code)
}

fn path(parts: &[&str]) -> String {
    parts
        .iter()
        .collect::<PathBuf>()
        .to_string_lossy()
        .into_owned()
}

#[test]
fn writes_an_unfixable_error_with_its_file_and_line() {
    // Arrange
    let dir = folder(&[""]);
    let files = [(dir.path().join("a.js"), vec![unfixable("Bad tag", Some(3))])];

    // Act
    let result = report(dir.path(), &options(), &files);

    // Assert
    assert_eq!(
        result,
        (String::new(), "Error    a.js:3\nBad tag\n\n".to_owned())
    );
}

#[test]
fn writes_each_sentence_of_a_message_on_its_own_line() {
    // Arrange
    let dir = folder(&[""]);
    let files = [(
        dir.path().join("a.js"),
        vec![unfixable("One. Two. Three", Some(1))],
    )];

    // Act
    let result = report(dir.path(), &options(), &files);

    // Assert
    assert_eq!(result.1, "Error    a.js:1\nOne\nTwo\nThree\n\n");
}

#[test]
fn leaves_out_a_missing_line() {
    // Arrange
    let dir = folder(&[""]);
    let files = [(dir.path().join("a.js"), vec![unfixable("Bad file", None)])];

    // Act
    let result = report(dir.path(), &options(), &files);

    // Assert
    assert_eq!(result.1, "Error    a.js\nBad file\n\n");
}

#[test]
fn leaves_out_line_zero() {
    // Arrange
    let dir = folder(&[""]);
    let files = [(
        dir.path().join("a.js"),
        vec![unfixable("Bad file", Some(0))],
    )];

    // Act
    let result = report(dir.path(), &options(), &files);

    // Assert
    assert_eq!(result.1, "Error    a.js\nBad file\n\n");
}

#[test]
fn writes_a_mismatched_checksum_as_a_mismatch_at_the_line_to_fix() {
    // Arrange
    let dir = folder(&[""]);
    let error = fixable(ErrorCode::MismatchedChecksum, "Changed", 4);
    let files = [(dir.path().join("a.js"), vec![error])];

    // Act
    let result = report(dir.path(), &options(), &files);

    // Assert
    assert_eq!(
        result,
        ("Mismatch a.js:4\nChanged\n\n".to_owned(), String::new())
    );
}

#[test]
fn writes_a_pending_migration_as_a_migration() {
    // Arrange
    let dir = folder(&[""]);
    let error = fixable(ErrorCode::PendingMigration, "Moved", 4);
    let files = [(dir.path().join("a.js"), vec![error])];

    // Act
    let result = report(dir.path(), &options(), &files);

    // Assert
    assert_eq!(
        result,
        ("Migrate  a.js:4\nMoved\n\n".to_owned(), String::new())
    );
}

#[test]
fn writes_other_fixable_problems_as_warnings() {
    // Arrange
    let dir = folder(&[""]);
    let files = [(dir.path().join("a.js"), vec![deletable("Duplicate", 2)])];

    // Act
    let result = report(dir.path(), &options(), &files);

    // Assert
    assert_eq!(
        result,
        (String::new(), "Warning  a.js:2\nDuplicate\n\n".to_owned())
    );
}

#[test]
fn writes_the_root_that_stopped_checking_a_file_after_its_problems() {
    // Arrange
    let dir = folder(&[""]);
    let failure = RootMarkerError::NotFound {
        marker: "m".to_owned(),
        from: PathBuf::from("/x"),
    };
    let mut log = logger();
    let options = options();
    let mut sink = OutputSink::new(&options, dir.path(), "checksync", &mut log);

    // Act
    sink.add_file(
        &dir.path().join("a.js"),
        &[unfixable("Bad", Some(1))],
        Some(&failure),
    )
    .unwrap();
    drop(sink);

    // Assert
    assert_eq!(
        streams(log).1,
        format!(
            "Error    a.js:1\nBad\n\nError    a.js update encountered error: Error: {failure}\n"
        )
    );
}

#[test]
fn refuses_a_file_with_the_same_path_from_another_root() {
    // Arrange
    let dir = folder(&["one", "two"]);
    let options = options();
    let mut log = logger();
    let mut sink = OutputSink::new(&options, dir.path(), "checksync", &mut log);
    let one = dir.path().join("one").join("a.js");
    sink.add_file(&one, &[unfixable("Bad", Some(1))], None)
        .unwrap();

    // Act
    let result = sink.add_file(&dir.path().join("two").join("a.js"), &[], None);

    // Assert
    assert_eq!(
        result,
        Err(SinkError::DifferentRoots(DifferentRootsError {
            file: PathBuf::from("two").join("a.js"),
            other_file: PathBuf::from("one").join("a.js"),
            root_marker: "package.json".to_owned(),
        }))
    );
}

#[test]
fn names_the_configured_root_marker_when_refusing_a_file() {
    // Arrange
    let dir = TempDir::new().unwrap();
    for root in ["one", "two"] {
        fs::create_dir_all(dir.path().join(root)).unwrap();
        fs::write(dir.path().join(root).join(".root"), "").unwrap();
    }
    let options = Options {
        root_marker: Some(".root".to_owned()),
        root: None,
        ..options()
    };
    let mut log = logger();
    let mut sink = OutputSink::new(&options, dir.path(), "checksync", &mut log);
    let one = dir.path().join("one").join("a.js");
    sink.add_file(&one, &[unfixable("Bad", Some(1))], None)
        .unwrap();

    // Act
    let result = sink.add_file(&dir.path().join("two").join("a.js"), &[], None);

    // Assert
    let Err(SinkError::DifferentRoots(error)) = result else {
        panic!("expected a different roots error, got {result:?}");
    };
    assert_eq!(error.root_marker, ".root");
}

#[test]
fn accepts_a_file_with_the_same_path_from_another_root_as_a_file_without_problems() {
    // Arrange
    let dir = folder(&["one", "two"]);
    let options = options();
    let mut log = logger();
    let mut sink = OutputSink::new(&options, dir.path(), "checksync", &mut log);
    sink.add_file(&dir.path().join("one").join("a.js"), &[], None)
        .unwrap();

    // Act
    let result = sink.add_file(
        &dir.path().join("two").join("a.js"),
        &[unfixable("Bad", Some(1))],
        None,
    );

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn tells_files_without_a_root_apart_by_their_whole_paths() {
    // Arrange
    let dir = TempDir::new().unwrap();
    let options = Options {
        root_marker: Some("checksync-test-marker-that-is-nowhere".to_owned()),
        root: None,
        ..options()
    };
    let mut log = logger();
    let mut sink = OutputSink::new(&options, dir.path(), "checksync", &mut log);
    sink.add_file(
        &dir.path().join("one").join("a.js"),
        &[unfixable("Bad", Some(1))],
        None,
    )
    .unwrap();

    // Act
    let result = sink.add_file(
        &dir.path().join("two").join("a.js"),
        &[unfixable("Bad", Some(1))],
        None,
    );

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn describes_files_under_different_roots() {
    // Arrange
    let error = DifferentRootsError {
        file: PathBuf::from("b"),
        other_file: PathBuf::from("a"),
        root_marker: "m".to_owned(),
    };

    // Act
    let result = error.to_string();

    // Assert
    assert_eq!(
        result,
        "Cannot check b and a in the same run: they are under different root folders (the \
         closest folders above them containing m). Check them separately, or set --root-marker \
         (or rootMarker in your configuration) to a file that only a folder above both of them \
         contains."
    );
}

#[test]
fn says_everything_is_in_sync_when_there_are_no_problems() {
    // Arrange
    let dir = folder(&[""]);
    let files = [(dir.path().join("a.js"), Vec::new())];

    // Act
    let result = run(dir.path(), &options(), &files);

    // Assert
    assert_eq!(
        result,
        (
            ("🎉  Everything is in sync!\n".to_owned(), String::new()),
            ExitCode::Success
        )
    );
}

#[test]
fn gives_the_command_that_updates_tags_that_are_out_of_sync() {
    // Arrange
    let dir = folder(&[""]);
    let files = [
        (
            dir.path().join("a.js"),
            vec![fixable(ErrorCode::MismatchedChecksum, "A", 1)],
        ),
        (
            dir.path().join("b.js"),
            vec![fixable(ErrorCode::MismatchedChecksum, "B", 1)],
        ),
    ];

    // Act
    let result = run(dir.path(), &options(), &files);

    // Assert
    assert_eq!(
        result,
        (
            (
                "Mismatch a.js:1\nA\n\nMismatch b.js:1\nB\n\n\n🛠  Desynchronized blocks \
                 detected. Check them and update as required before resynchronizing:\n  \n  \
                 checksync -u a.js b.js\n"
                    .to_owned(),
                String::new()
            ),
            ExitCode::DesynchronizedBlocks
        )
    );
}

#[test]
fn lists_the_files_with_problems_that_cannot_be_fixed() {
    // Arrange
    let dir = folder(&[""]);
    let files = [
        (dir.path().join("a.js"), vec![unfixable("A", Some(1))]),
        (
            dir.path().join("sub").join("b.js"),
            vec![unfixable("B", Some(1))],
        ),
    ];

    // Act
    let result = run(dir.path(), &options(), &files);

    // Assert
    assert_eq!(
        result,
        (
            (
                format!(
                    "\n🛑  Unfixable errors found. Fix the errors in these files and try \
                     again.\n  a.js\n  {}\n",
                    path(&["sub", "b.js"])
                ),
                "Error    a.js:1\nA\n\n".to_owned()
                    + &format!("Error    {}:1\nB\n\n", path(&["sub", "b.js"]))
            ),
            ExitCode::ParseErrors
        )
    );
}

#[test]
fn says_to_fix_the_errors_first_when_some_problems_cannot_be_fixed() {
    // Arrange
    let dir = folder(&[""]);
    let files = [
        (
            dir.path().join("a.js"),
            vec![fixable(ErrorCode::MismatchedChecksum, "A", 1)],
        ),
        (dir.path().join("b.js"), vec![unfixable("B", Some(1))]),
    ];

    // Act
    let result = run(dir.path(), &options(), &files);

    // Assert
    assert_eq!(
        result,
        (
            (
                "Mismatch a.js:1\nA\n\n\n🛑  Desynchronized blocks detected and parsing errors \
                 were found. Fix the errors, update the blocks, then update the sync-start tags \
                 using:\n  \n  checksync -u a.js\n\n🛑  Unfixable errors found. Fix the errors \
                 in these files and try again.\n  b.js\n"
                    .to_owned(),
                "Error    b.js:1\nB\n\n".to_owned()
            ),
            ExitCode::ParseErrors
        )
    );
}

#[test]
fn gives_the_comments_and_root_marker_in_the_command_when_configured() {
    // Arrange
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join(".root"), "").unwrap();
    let options = Options {
        comments: vec!["--".to_owned(), "//".to_owned()],
        root_marker: Some(".root".to_owned()),
        root: None,
        ..options()
    };
    let files = [(
        dir.path().join("a.js"),
        vec![fixable(ErrorCode::MismatchedChecksum, "A", 1)],
    )];

    // Act
    let ((out, _), _) = run(dir.path(), &options, &files);

    // Assert
    assert_eq!(
        out.lines().last(),
        Some("  checksync -c \"-- //\" -m \".root\" -u a.js")
    );
}

#[test]
fn gives_the_root_folder_instead_of_the_root_marker_in_the_command() {
    // Arrange
    let dir = TempDir::new().unwrap();
    let options = Options {
        root_marker: Some(".root".to_owned()),
        root: Some(dir.path().join("lib")),
        ..options()
    };
    let files = [(
        dir.path().join("lib/a.js"),
        vec![fixable(ErrorCode::MismatchedChecksum, "A", 1)],
    )];

    // Act
    let ((out, _), _) = run(dir.path(), &options, &files);

    // Assert
    assert_eq!(
        out.lines().last(),
        Some(
            format!(
                "  checksync --root \"lib\" -u {}",
                Path::new("lib").join("a.js").display()
            )
            .as_str()
        )
    );
}

#[test]
fn gives_the_working_folder_as_the_root_folder_in_the_command() {
    // Arrange
    let dir = TempDir::new().unwrap();
    let options = Options {
        root: Some(dir.path().to_path_buf()),
        ..options()
    };
    let files = [(
        dir.path().join("a.js"),
        vec![fixable(ErrorCode::MismatchedChecksum, "A", 1)],
    )];

    // Act
    let ((out, _), _) = run(dir.path(), &options, &files);

    // Assert
    assert_eq!(out.lines().last(), Some("  checksync --root \".\" -u a.js"));
}

#[test]
fn sorts_strings_by_their_utf16_code_units() {
    // Act
    let result = js_sorted(&["\u{FF61}", "\u{10000}", "a"]);

    // Assert
    assert_eq!(result, vec!["a", "\u{10000}", "\u{FF61}"]);
}

/// Creates a folder with a `package.json`, returning it and its path with symlinks resolved.
///
/// Annotations resolve symlinks in the workspace, as checking does in the paths
/// of the files found, so the files reported are named by the real path too.
/// On macOS, for one, the temporary folder is behind a symlink.
fn real_folder() -> (TempDir, PathBuf) {
    let dir = folder(&[""]);
    let root = real_path(dir.path()).unwrap();
    (dir, root)
}

/// Reports `files` with their errors, annotating them, and returns standard output.
fn annotate(cwd: &Path, files: &[(PathBuf, Vec<ErrorDetails>)]) -> String {
    annotate_with(cwd, &options(), files)
}

/// Reports `files` with their errors under `options`, annotating them, and returns standard output.
fn annotate_with(cwd: &Path, options: &Options, files: &[(PathBuf, Vec<ErrorDetails>)]) -> String {
    let mut log = logger().annotating(cwd.to_path_buf());
    let mut sink = OutputSink::new(options, cwd, "checksync", &mut log);
    for (file, errors) in files {
        sink.add_file(file, errors, None).unwrap();
    }
    drop(sink);
    streams(log).0
}

#[test]
fn annotates_an_unfixable_problem_as_an_error_at_its_line() {
    // Arrange
    let (_dir, root) = real_folder();
    let files = [(root.join("a.js"), vec![unfixable("Bad tag", Some(3))])];

    // Act
    let result = annotate(&root, &files);

    // Assert
    assert_eq!(
        result,
        "::error file=a.js,line=3,title=checksync%3A malformed-start-tag::Bad tag\n"
    );
}

#[test]
fn annotates_a_mismatched_checksum_as_an_error_at_the_line_to_fix() {
    // Arrange
    let (_dir, root) = real_folder();
    let files = [(
        root.join("a.js"),
        vec![fixable(ErrorCode::MismatchedChecksum, "Bad sum", 4)],
    )];

    // Act
    let result = annotate(&root, &files);

    // Assert
    assert_eq!(
        result,
        "Mismatch a.js:4\nBad sum\n\n\
         ::error file=a.js,line=4,title=checksync%3A mismatched-checksum::Bad sum\n"
    );
}

#[test]
fn annotates_a_pending_migration_as_a_warning() {
    // Arrange
    let (_dir, root) = real_folder();
    let files = [(
        root.join("a.js"),
        vec![fixable(ErrorCode::PendingMigration, "Old", 2)],
    )];

    // Act
    let result = annotate(&root, &files);

    // Assert
    assert_eq!(
        result,
        "Migrate  a.js:2\nOld\n\n\
         ::warning file=a.js,line=2,title=checksync%3A pending-migration::Old\n"
    );
}

#[test]
fn annotates_other_fixable_problems_as_warnings() {
    // Arrange
    let (_dir, root) = real_folder();
    let files = [(root.join("a.js"), vec![deletable("Twice", 5)])];

    // Act
    let result = annotate(&root, &files);

    // Assert
    assert_eq!(
        result,
        "::warning file=a.js,line=5,title=checksync%3A duplicate-target::Twice\n"
    );
}

#[test]
fn annotates_the_whole_file_with_the_root_that_stopped_checking_it() {
    // Arrange
    let (_dir, root) = real_folder();
    let failure = RootMarkerError::NotFound {
        marker: "m".to_owned(),
        from: PathBuf::from("/x"),
    };
    let options = options();
    let mut log = logger().annotating(root.clone());
    let mut sink = OutputSink::new(&options, &root, "checksync", &mut log);

    // Act
    sink.add_file(&root.join("a.js"), &[], Some(&failure))
        .unwrap();
    drop(sink);

    // Assert
    assert_eq!(
        streams(log).0,
        format!("::error file=a.js,title=checksync::{failure}\n")
    );
}

#[test]
fn does_not_annotate_the_root_that_stopped_checking_a_file_with_json() {
    // Arrange
    let (_dir, root) = real_folder();
    let failure = RootMarkerError::NotFound {
        marker: "m".to_owned(),
        from: PathBuf::from("/x"),
    };
    let options = options().with_json(true);
    let mut log = logger().annotating(root.clone());
    let mut sink = OutputSink::new(&options, &root, "checksync", &mut log);

    // Act
    sink.add_file(&root.join("a.js"), &[], Some(&failure))
        .unwrap();
    drop(sink);

    // Assert
    assert_eq!(streams(log).0, "");
}

#[test]
fn annotates_a_relative_file_as_relative_to_the_working_folder() {
    // Arrange
    let (_dir, root) = real_folder();
    let cwd = root.join("pkg");
    let options = options();
    let mut log = logger().annotating(root.clone());
    let mut sink = OutputSink::new(&options, &cwd, "checksync", &mut log);

    // Act
    sink.add_file(Path::new("a.js"), &[deletable("Twice", 5)], None)
        .unwrap();
    drop(sink);

    // Assert
    assert_eq!(
        streams(log).0,
        "::warning file=pkg/a.js,line=5,title=checksync%3A duplicate-target::Twice\n"
    );
}
