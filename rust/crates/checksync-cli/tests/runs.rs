//! Checks that the `checksync` binary runs a check and exits with its code.

use std::fs;
use std::process::Command;

use checksync_core::VERSION;
use tempfile::TempDir;

/// Creates a checksync root holding `a.js` and `b.js`, whose tags point at each other.
///
/// `a.js`'s checksum is `checksum`; `b.js`'s is right.
fn root(checksum: &str) -> TempDir {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("package.json"), "{}").unwrap();
    fs::write(
        dir.path().join("a.js"),
        format!("// sync-start:x {checksum} b.js\nline\n// sync-end:x\n"),
    )
    .unwrap();
    fs::write(
        dir.path().join("b.js"),
        "// sync-start:x 102760893 a.js\nline\n// sync-end:x\n",
    )
    .unwrap();
    dir
}

/// Returns a command that runs `checksync` in `dir` with `args`, without color or annotations.
fn checksync(dir: &TempDir, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_checksync"));
    command
        .args(args)
        .current_dir(dir.path())
        .env_remove("FORCE_COLOR")
        .env_remove("NO_COLOR")
        .env_remove("TERM")
        .env_remove("GITHUB_ACTIONS")
        .env_remove("GITHUB_WORKSPACE");
    command
}

#[test]
fn writes_the_result_to_standard_output() {
    // Arrange
    let dir = root("102760893");

    // Act
    let output = checksync(&dir, &["*.js"]).output().unwrap();

    // Assert
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "🎉  Everything is in sync!\n"
    );
}

#[test]
fn exits_with_the_code_of_the_result() {
    // Arrange
    let dir = root("1");

    // Act
    let status = checksync(&dir, &["*.js"]).status().unwrap();

    // Assert
    assert_eq!(status.code(), Some(3));
}

#[test]
fn writes_errors_to_standard_error() {
    // Arrange
    let dir = root("102760893");

    // Act
    let output = checksync(&dir, &["--bogus"]).output().unwrap();

    // Assert
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .ends_with("\nError    Unknown argument: bogus\n")
    );
}

#[test]
fn starts_standard_error_with_the_running_version() {
    // Arrange
    let dir = root("102760893");

    // Act
    let output = checksync(&dir, &["*.js"]).output().unwrap();

    // Assert
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .starts_with(&format!("checksync {VERSION} ("))
    );
}

#[test]
fn annotates_problems_in_github_actions() {
    // Arrange
    let dir = root("1");

    // Act
    let output = checksync(&dir, &["*.js"])
        .env("GITHUB_ACTIONS", "true")
        .env("GITHUB_WORKSPACE", dir.path())
        .output()
        .unwrap();

    // Assert
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("::error file=a.js,line=1,title=checksync%3A mismatched-checksum::")
    );
}
