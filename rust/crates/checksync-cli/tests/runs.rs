//! Checks that the `checksync` binary runs a check and exits with its code.

use std::fs;
use std::process::Command;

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

/// Returns a command that runs `checksync` in `dir` with `args`, without color.
fn checksync(dir: &TempDir, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_checksync"));
    command
        .args(args)
        .current_dir(dir.path())
        .env_remove("FORCE_COLOR")
        .env_remove("NO_COLOR")
        .env_remove("TERM");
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
    let output = checksync(&dir, &["--json"]).output().unwrap();

    // Assert
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "Error    Unknown argument: json\n"
    );
}
