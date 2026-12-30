use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{GetFilesError, expand_folder_pattern, get_files, get_files_with_log};
use crate::js::js_json_string_list;
use crate::output::{Format, Logger};
use crate::separators::normalize_separators;

fn io_error() -> GetFilesError {
    GetFilesError::Io {
        path: PathBuf::from("src"),
        error: io::Error::other("disk on fire"),
    }
}

#[test]
fn describes_a_pattern_that_is_too_long() {
    // Arrange
    let error = GetFilesError::PatternTooLong {
        pattern: "{a,b}".to_owned(),
    };

    // Act
    let result = error.to_string();

    // Assert
    assert_eq!(result, "pattern is too long to expand its braces: {a,b}");
}

#[test]
fn describes_a_pattern_with_too_many_expansions() {
    // Arrange
    let error = GetFilesError::TooManyPatterns {
        pattern: "{a,b}".to_owned(),
    };

    // Act
    let result = error.to_string();

    // Assert
    assert_eq!(
        result,
        "pattern's braces expand to too many patterns: {a,b}"
    );
}

#[test]
fn describes_an_io_error_with_its_path() {
    // Arrange
    let error = io_error();

    // Act
    let result = error.to_string();

    // Assert
    assert_eq!(result, "cannot read src: disk on fire");
}

#[test]
fn gives_the_io_error_as_its_source() {
    // Arrange
    let error = io_error();

    // Act
    let result = error.source().map(ToString::to_string);

    // Assert
    assert_eq!(result.as_deref(), Some("disk on fire"));
}

#[test]
fn has_no_source_for_a_pattern_error() {
    // Arrange
    let error = GetFilesError::TooManyPatterns {
        pattern: "{a,b}".to_owned(),
    };

    // Act
    let result = error.source();

    // Assert
    assert!(result.is_none());
}

fn too_many_message(pattern: &str) -> String {
    format!("pattern's braces expand to too many patterns: {pattern}")
}

fn write(root: &Path, file: &str, contents: &str) {
    let path = root.join(file);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|&value| value.to_owned()).collect()
}

#[test]
fn finds_everything_below_a_named_folder() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    write(cwd.path(), "src/a.js", "");
    write(cwd.path(), "src/nested/b.js", "");

    // Act
    let result = get_files(&strings(&["src"]), &[], &[], cwd.path()).unwrap();

    // Assert
    assert_eq!(
        result,
        vec![
            cwd.path().join("src/a.js"),
            cwd.path().join("src/nested/b.js")
        ]
    );
}

#[test]
fn finds_everything_below_a_folder_named_with_a_trailing_slash() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    write(cwd.path(), "src/a.js", "");

    // Act
    let result = get_files(&strings(&["src/"]), &[], &[], cwd.path()).unwrap();

    // Assert
    assert_eq!(result, vec![cwd.path().join("src/a.js")]);
}

#[test]
fn writes_what_it_finds_as_verbose_messages() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    write(cwd.path(), ".gitignore", "b.js\n");
    write(cwd.path(), "a.js", "");
    write(cwd.path(), "b.js", "");
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), true);

    // Act
    get_files_with_log(
        &strings(&["*.js"]),
        &strings(&["c.js"]),
        &strings(&[".gitignore"]),
        cwd.path(),
        &mut log,
    )
    .unwrap();

    // Assert
    let ignore_file = normalize_separators(&cwd.path().join(".gitignore").to_string_lossy());
    let found = cwd.path().join("a.js").to_string_lossy().into_owned();
    assert_eq!(
        String::from_utf8(log.into_streams().0).unwrap(),
        format!(
            "Verbose  Ignore files: {}\nVerbose  Include globs: [\n    \"*.js\"\n]\n\
             Verbose  Exclude globs: [\n    \"c.js\"\n]\n\
             Verbose  IGNORED  : b.js by .gitignore\nVerbose  Discovered paths: {}\n",
            js_json_string_list(&[ignore_file]),
            js_json_string_list(&[found])
        )
    );
}

/// Finds `*.js` files in `cwd` with the given ignore files, and returns the verbose messages.
fn verbose_messages(cwd: &Path, ignore_file_globs: &[&str]) -> Vec<String> {
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), true);
    get_files_with_log(
        &strings(&["*.js"]),
        &[],
        &strings(ignore_file_globs),
        cwd,
        &mut log,
    )
    .unwrap();
    let out = String::from_utf8(log.into_streams().0).unwrap();
    out.lines()
        .filter(|line| line.starts_with("Verbose"))
        .map(ToOwned::to_owned)
        .collect()
}

#[test]
fn says_nothing_about_ignore_files_when_the_default_one_is_missing() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    write(cwd.path(), "a.js", "");

    // Act
    let result = verbose_messages(cwd.path(), &[".gitignore"]);

    // Assert
    assert_eq!(result[0], "Verbose  Include globs: [");
}

#[test]
fn lists_no_ignore_files_when_none_are_configured() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    write(cwd.path(), "a.js", "");

    // Act
    let result = verbose_messages(cwd.path(), &[]);

    // Assert
    assert_eq!(result[0], "Verbose  Ignore files: []");
}

#[test]
fn leaves_out_excluded_files() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    write(cwd.path(), "a.js", "");
    write(cwd.path(), "b.js", "");

    // Act
    let result = get_files(&strings(&["*.js"]), &strings(&["b.js"]), &[], cwd.path()).unwrap();

    // Assert
    assert_eq!(result, vec![cwd.path().join("a.js")]);
}

#[test]
fn leaves_out_files_an_ignore_file_ignores() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    write(cwd.path(), ".gitignore", "b.js\n");
    write(cwd.path(), "a.js", "");
    write(cwd.path(), "b.js", "");

    // Act
    let result = get_files(
        &strings(&["*.js"]),
        &[],
        &strings(&[".gitignore"]),
        cwd.path(),
    )
    .unwrap();

    // Assert
    assert_eq!(result, vec![cwd.path().join("a.js")]);
}

#[test]
fn fails_for_an_include_whose_braces_expand_too_far() {
    // Arrange
    let cwd = TempDir::new().unwrap();

    // Act
    let result = get_files(&["{a,b}".repeat(20)], &[], &[], cwd.path()).map(|_| ());

    // Assert
    assert_eq!(
        result.unwrap_err().to_string(),
        too_many_message(&"{a,b}".repeat(20))
    );
}

#[test]
fn fails_for_an_ignore_file_glob_whose_braces_expand_too_far() {
    // Arrange
    let cwd = TempDir::new().unwrap();

    // Act
    let result = get_files(&strings(&["*.js"]), &[], &["{a,b}".repeat(20)], cwd.path()).map(|_| ());

    // Assert
    assert_eq!(
        result.unwrap_err().to_string(),
        too_many_message(&"{a,b}".repeat(20))
    );
}

#[test]
fn fails_with_the_ignore_files_error_when_the_includes_fail_too() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    let bad_include = "{a,b}".repeat(20);
    let bad_ignore_file = "{c,d}".repeat(20);
    let expected = too_many_message(&bad_ignore_file);

    // Act
    let result = get_files(&[bad_include], &[], &[bad_ignore_file], cwd.path()).map(|_| ());

    // Assert
    assert_eq!(result.unwrap_err().to_string(), expected);
}

#[test]
fn writes_the_globs_before_failing_for_an_include() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    let bad_include = "{a,b}".repeat(20);
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), true);

    // Act
    let _ = get_files_with_log(
        std::slice::from_ref(&bad_include),
        &[],
        &strings(&["missing"]),
        cwd.path(),
        &mut log,
    );

    // Assert
    assert_eq!(
        String::from_utf8(log.into_streams().0).unwrap(),
        format!(
            "Verbose  Ignore files: []\nVerbose  Include globs: {}\nVerbose  Exclude globs: []\n",
            js_json_string_list(&[bad_include])
        )
    );
}

#[test]
fn fails_when_a_folder_cannot_be_read() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    let too_long = format!("{}/*.js", "a".repeat(300));

    // Act
    let result = get_files(&[too_long], &[], &[], cwd.path()).map(|_| ());

    // Assert
    assert!(result.unwrap_err().to_string().starts_with("cannot read "));
}

#[test]
fn expands_a_folder_to_everything_below_it() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    fs::create_dir(cwd.path().join("src")).unwrap();

    // Act
    let result = expand_folder_pattern("src", cwd.path());

    // Assert
    assert_eq!(result, "src/**");
}

#[test]
fn keeps_a_trailing_slash_when_expanding() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    fs::create_dir(cwd.path().join("src")).unwrap();

    // Act
    let result = expand_folder_pattern("src/", cwd.path());

    // Assert
    assert_eq!(result, "src//**");
}

#[test]
fn expands_the_working_folder() {
    // Arrange
    let cwd = TempDir::new().unwrap();

    // Act
    let result = expand_folder_pattern(".", cwd.path());

    // Assert
    assert_eq!(result, "./**");
}

#[test]
fn keeps_a_file() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    fs::write(cwd.path().join("a.js"), "").unwrap();

    // Act
    let result = expand_folder_pattern("a.js", cwd.path());

    // Assert
    assert_eq!(result, "a.js");
}

#[test]
fn keeps_a_path_that_does_not_exist() {
    // Arrange
    let cwd = TempDir::new().unwrap();

    // Act
    let result = expand_folder_pattern("missing", cwd.path());

    // Assert
    assert_eq!(result, "missing");
}

// Windows doesn't allow `*` in a folder name, so only Unix can have a
// folder that a pattern with a star names exactly.
#[cfg(unix)]
#[test]
fn keeps_a_pattern_with_a_star() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    fs::create_dir(cwd.path().join("s*")).unwrap();

    // Act
    let result = expand_folder_pattern("s*", cwd.path());

    // Assert
    assert_eq!(result, "s*");
}

#[cfg(unix)]
#[test]
fn keeps_a_link_to_a_folder() {
    // Arrange
    let cwd = TempDir::new().unwrap();
    fs::create_dir(cwd.path().join("src")).unwrap();
    std::os::unix::fs::symlink("src", cwd.path().join("link")).unwrap();

    // Act
    let result = expand_folder_pattern("link", cwd.path());

    // Assert
    assert_eq!(result, "link");
}
