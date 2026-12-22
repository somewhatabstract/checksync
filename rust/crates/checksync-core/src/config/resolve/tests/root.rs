//! Tests of the root folder that settings resolve to.

use std::path::PathBuf;

use super::{folder, given_config, options, resolve};
use crate::config::resolve::resolve_options;
use crate::config::{ConfigSource, GivenOptions};
use crate::exit_code::ExitCode;
use crate::output::{Format, Logger};

#[test]
fn uses_the_root_folder_given_relative_to_the_working_folder() {
    // Arrange
    let (_dir, cwd) = folder(&[("lib/a.js", "")]);
    let given = GivenOptions {
        root: Some(PathBuf::from("lib")),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.root, Some(cwd.join("lib")));
}

#[test]
fn finds_the_configuration_file_in_the_root_folder_given() {
    // Arrange
    let (_dir, cwd) = folder(&[
        ("lib/.checksyncrc", r#"{"json": true}"#),
        ("lib/a/b.js", ""),
    ]);
    let given = GivenOptions {
        root: Some(PathBuf::from("..")),
        ..GivenOptions::default()
    };

    // Act
    let result = options(given, &cwd.join("lib/a"));

    // Assert
    assert!(result.json);
}

#[test]
fn fails_for_a_root_folder_that_does_not_exist() {
    // Arrange
    let (_dir, cwd) = folder(&[]);
    let given = GivenOptions {
        root: Some(PathBuf::from("missing")),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = resolve(given, &cwd).0;

    // Assert
    assert_eq!(result, Err(ExitCode::Catastrophic));
}

#[test]
fn fails_for_a_root_folder_that_is_a_file() {
    // Arrange
    let (_dir, cwd) = folder(&[("a.js", "")]);
    let given = GivenOptions {
        root: Some(PathBuf::from("a.js")),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = resolve(given, &cwd).0;

    // Assert
    assert_eq!(result, Err(ExitCode::Catastrophic));
}

#[test]
fn says_why_the_root_folder_cannot_be_used() {
    // Arrange
    let (_dir, cwd) = folder(&[("a.js", "")]);
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), false);
    let given = GivenOptions {
        root: Some(PathBuf::from("a.js")),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let _ = resolve_options(given, &cwd, &mut log);

    // Assert
    let (_, err) = log.into_streams();
    assert!(
        String::from_utf8(err)
            .unwrap()
            .contains("Unable to use the root folder a.js: not a folder"),
    );
}

#[test]
fn replaces_the_root_marker_of_the_configuration_file_with_the_root_folder() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", r#"{"rootMarker": ".git"}"#)]);
    let given = GivenOptions {
        root: Some(PathBuf::from(".")),
        ..given_config(ConfigSource::File(PathBuf::from("rc.json")))
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!((result.root, result.root_marker), (Some(cwd), None));
}

#[test]
fn uses_the_root_marker_for_an_empty_root_folder() {
    // Arrange
    let (_dir, cwd) = folder(&[]);
    let given = GivenOptions {
        root: Some(PathBuf::new()),
        ..given_config(ConfigSource::Skip)
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.root, None);
}

#[test]
fn uses_the_root_folder_of_the_configuration_file_relative_to_its_folder() {
    // Arrange
    let (_dir, cwd) = folder(&[("cfg/rc.json", r#"{"root": "lib"}"#), ("cfg/lib/a.js", "")]);
    let given = given_config(ConfigSource::File(PathBuf::from("cfg/rc.json")));

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.root, Some(cwd.join("cfg/lib")));
}

#[test]
fn replaces_the_root_folder_of_the_configuration_file_with_the_root_folder_given() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", r#"{"root": "lib"}"#), ("lib/a.js", "")]);
    let given = GivenOptions {
        root: Some(PathBuf::from(".")),
        ..given_config(ConfigSource::File(PathBuf::from("rc.json")))
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(result.root, Some(cwd));
}

#[test]
fn replaces_the_root_folder_of_the_configuration_file_with_the_root_marker_given() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", r#"{"root": "lib"}"#), ("lib/a.js", "")]);
    let given = GivenOptions {
        root_marker: Some(".git".to_owned()),
        ..given_config(ConfigSource::File(PathBuf::from("rc.json")))
    };

    // Act
    let result = options(given, &cwd);

    // Assert
    assert_eq!(
        (result.root, result.root_marker),
        (None, Some(".git".to_owned()))
    );
}

#[test]
fn refuses_a_root_folder_of_the_configuration_file_that_does_not_exist() {
    // Arrange
    let (_dir, cwd) = folder(&[("rc.json", r#"{"root": "missing"}"#)]);
    let given = given_config(ConfigSource::File(PathBuf::from("rc.json")));

    // Act
    let result = resolve(given, &cwd).0;

    // Assert
    assert_eq!(result, Err(ExitCode::BadConfig));
}

#[test]
fn names_the_whole_path_of_a_root_folder_of_the_configuration_file_that_cannot_be_used() {
    // Arrange
    let (_dir, cwd) = folder(&[("sub/rc.json", r#"{"root": "a.js"}"#), ("sub/a.js", "")]);
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), false);
    let given = given_config(ConfigSource::File(PathBuf::from("sub/rc.json")));

    // Act
    let _ = resolve_options(given, &cwd, &mut log);

    // Assert
    let (_, err) = log.into_streams();
    let expected = format!(
        "Unable to use the root folder {}: not a folder",
        cwd.join("sub").join("a.js").display()
    );
    assert!(String::from_utf8(err).unwrap().contains(&expected));
}
