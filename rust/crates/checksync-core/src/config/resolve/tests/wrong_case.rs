//! Paths typed in another case than their names on disk, on the systems
//! whose disks ignore case.

use std::path::PathBuf;

use super::{folder, given_config, options, resolve, strings};
use crate::config::{ConfigSource, GivenOptions};

#[test]
fn uses_the_real_names_of_the_files_given() {
    // Arrange
    let (_dir, cwd) = folder(&[("sub/a.js", "")]);
    let given = GivenOptions {
        include_globs: strings(&["SUB/A.JS", "Sub/*.js"]),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.include_globs, ["sub/a.js", "sub/*.js"]);
}

#[test]
fn keeps_the_case_of_the_configuration_files_globs() {
    // Arrange
    let (_dir, cwd) = folder(&[
        ("rc.json", r#"{"includeGlobs": ["SUB/A.JS"]}"#),
        ("sub/a.js", ""),
    ]);
    let given = given_config(ConfigSource::File(PathBuf::from("rc.json")));

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.include_globs, ["SUB/A.JS"]);
}

#[test]
fn uses_the_real_names_of_the_globs_to_ignore_given() {
    // Arrange
    let (_dir, cwd) = folder(&[("sub/gen/a.js", "")]);
    let given = GivenOptions {
        exclude_globs: Some(strings(&["SUB/gen/**"])),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.exclude_globs, ["sub/gen/**"]);
}

#[test]
fn uses_the_real_name_of_the_configuration_files_root_folder() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", r#"{"root": "SUB"}"#), ("sub/a.js", "")]);
    let given = given_config(ConfigSource::File(PathBuf::from("rc.json")));

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.root, Some(cwd.join("sub")));
}

#[test]
fn uses_the_real_names_of_the_ignore_files_given() {
    // Arrange
    let (_dir, cwd) = folder(&[(".gitignore", "")]);
    let given = GivenOptions {
        ignore_files: Some(strings(&[".GITIGNORE"])),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.ignore_files, [".gitignore"]);
}

#[test]
fn runs_in_the_real_folder_of_the_configuration_file_given() {
    // Arrange
    let (_dir, cwd) = folder(&[("sub/rc.json", "{}")]);
    let given = given_config(ConfigSource::File(PathBuf::from("SUB/RC.json")));

    // Act
    let result = resolve(given, &cwd).0;

    // Assert
    assert_eq!(result.map(|(_, folder)| folder), Ok(cwd.join("sub")));
}

#[test]
fn uses_the_real_name_of_the_root_folder_given() {
    // Arrange
    let (_dir, cwd) = folder(&[("sub/a.js", "")]);
    let given = GivenOptions {
        root: Some(PathBuf::from("SUB")),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.root, Some(cwd.join("sub")));
}
