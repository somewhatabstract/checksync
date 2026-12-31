use std::fs;
use std::path::{Path, PathBuf};

use indexmap::IndexMap;
use rstest::rstest;
use tempfile::TempDir;

use serde_json::{Value, json};

use super::{ConfigError, ConfigFile, is_empty};
use crate::migration::{MigrationMode, MigrationOptions};
use crate::output::{Format, Logger};

/// Creates a folder holding a configuration file, `config.json`, with `text`.
fn folder(text: &str) -> (TempDir, PathBuf) {
    let dir = TempDir::new().unwrap();
    let path = dir.path().to_path_buf();
    fs::write(path.join("config.json"), text).unwrap();
    (dir, path)
}

/// Loads `path` from `cwd`, and returns the result with what was written to
/// the standard output and the standard error.
fn load(path: &Path, cwd: &Path) -> (Result<ConfigFile, ConfigError>, String, String) {
    let mut log = Logger::new(Vec::new(), Vec::new(), Format::new(false), true);
    let result = ConfigFile::load(path, cwd, &mut log);
    let (out, err) = log.into_streams();
    (
        result,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn reads_each_setting() {
    // Arrange
    let (_dir, cwd) = folder(
        r#"{
            "includeGlobs": ["src/**"],
            "excludeGlobs": ["**/gen/**"],
            "ignoreFiles": [],
            "comments": ["//"],
            "allowEmptyTags": true,
            "rootMarker": ".root",
            "json": true,
            "autoFix": true,
            "dryRun": false,
            "migration": {"mode": "all", "mappings": [{"to": "u/", "from": ["ab/"]}]}
        }"#,
    );

    // Act
    let (result, _, _) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(
        result,
        Ok(ConfigFile {
            include_globs: Some(vec!["src/**".to_owned()]),
            exclude_globs: Some(vec!["**/gen/**".to_owned()]),
            ignore_files: Some(Vec::new()),
            comments: Some(vec!["//".to_owned()]),
            allow_empty_tags: Some(true),
            root_marker: Some(".root".to_owned()),
            root: None,
            json: Some(true),
            auto_fix: Some(true),
            dry_run: Some(false),
            migration: Some(MigrationOptions {
                mode: MigrationMode::All,
                mappings: IndexMap::from([("ab/".to_owned(), "u/".to_owned())]),
            }),
            crab: false,
        })
    );
}

#[test]
fn reads_the_root_folder() {
    // Arrange
    let (_dir, cwd) = folder(r#"{"root": "lib"}"#);

    // Act
    let (result, _, _) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(result.map(|config| config.root), Ok(Some("lib".to_owned())));
}

#[test]
fn refuses_both_a_root_folder_and_a_root_marker() {
    // Arrange
    let (_dir, cwd) = folder(r#"{"root": "lib", "rootMarker": ".git"}"#);

    // Act
    let (_, _, err) = load(Path::new("config.json"), &cwd);

    // Assert
    assert!(
        err.contains("The options root and rootMarker are mutually exclusive"),
        "{err}"
    );
}

#[test]
fn refuses_an_empty_root_folder() {
    // Arrange
    let (_dir, cwd) = folder(r#"{"root": ""}"#);

    // Act
    let (_, _, err) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(
        err,
        "Error    config.json\n\"root\" does not satisfy the schema's \"minLength\" rule\n\n"
    );
}

#[test]
fn gives_nothing_for_settings_left_out() {
    // Arrange
    let (_dir, cwd) = folder(r#"{"$comment": "nothing set"}"#);

    // Act
    let (result, _, _) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(result, Ok(ConfigFile::default()));
}

#[test]
fn reads_an_absolute_path() {
    // Arrange
    let (_dir, folder_path) = folder("{}");
    let other = TempDir::new().unwrap();

    // Act
    let (result, _, _) = load(&folder_path.join("config.json"), other.path());

    // Assert
    assert_eq!(result, Ok(ConfigFile::default()));
}

#[test]
fn describes_each_step_when_verbose() {
    // Arrange
    let (_dir, cwd) = folder("{}");

    // Act
    let (_, out, _) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(
        out,
        "Verbose  Loading configuration from config.json\n\
         Verbose  Validating configuration\n\
         Verbose  Configuration is valid\n"
    );
}

#[test]
fn names_the_file_with_the_way_it_fails_the_schema() {
    // Arrange
    let (_dir, cwd) = folder(r#"{"comments": "//"}"#);

    // Act
    let (_, _, err) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(
        err,
        "Error    config.json\n\"comments\" does not satisfy the schema's \"type\" rule\n\n"
    );
}

#[test]
fn refuses_a_configuration_that_fails_the_schema() {
    // Arrange
    let (_dir, cwd) = folder(r#"{"comments": "//"}"#);

    // Act
    let (result, _, _) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(
        result.unwrap_err().to_string(),
        "Unable to load rc file: config.json"
    );
}

#[test]
fn refuses_json_that_is_not_an_object() {
    // Arrange
    let (_dir, cwd) = folder("[]");

    // Act
    let (_, _, err) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(
        err,
        "Error    config.json\nThe configuration must be a JSON object\n\n"
    );
}

#[test]
fn refuses_text_that_is_not_json() {
    // Arrange
    let (_dir, cwd) = folder("{\"a\": ");

    // Act
    let (_, _, err) = load(Path::new("config.json"), &cwd);

    // Assert
    assert!(err.starts_with("Error    config.json\nCould not parse the JSON: "));
}

#[test]
fn refuses_a_file_that_cannot_be_read() {
    // Arrange
    let (_dir, cwd) = folder("{}");

    // Act
    let (_, _, err) = load(Path::new("missing.json"), &cwd);

    // Assert
    assert!(err.starts_with("Error    missing.json\nCould not read the file: "));
}

#[test]
fn names_each_migration_prefix_mapped_to_more_than_one_replacement() {
    // Arrange
    let (_dir, cwd) = folder(
        r#"{"migration": {"mappings": [
            {"to": "a/", "from": ["x/"]},
            {"to": "b/", "from": ["x/"]}
        ]}}"#,
    );

    // Act
    let (_, _, err) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(
        err,
        "Error    config.json\nPrefix x/ is mapped to multiple targets: a/, b/\n\n\
         Error    config.json\nDuplicate prefixes in migration configuration\n\n"
    );
}

#[test]
fn puts_each_sentence_of_a_problem_on_its_own_line() {
    // Arrange
    let (_dir, cwd) = folder("{}");
    fs::create_dir(cwd.join("folder.json")).unwrap();

    // Act
    let (_, _, err) = load(Path::new("folder.json"), &cwd);

    // Assert
    assert!(!err.contains(". "));
}

#[rstest]
#[case::null_and_empty_text(r#"{"$schema": null, "$schemaVersion": ""}"#)]
#[case::false_and_zero(r#"{"$schema": false, "$schemaVersion": 0}"#)]
#[case::empty_text_and_false(r#"{"$schema": "", "$schemaVersion": false}"#)]
fn takes_empty_schema_details_as_not_given(#[case] text: &str) {
    // Arrange
    let (_dir, cwd) = folder(text);

    // Act
    let (result, _, _) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(result, Ok(ConfigFile::default()));
}

#[test]
fn checks_schema_details_that_are_given() {
    // Arrange
    let (_dir, cwd) = folder(r#"{"$schemaVersion": "1"}"#);

    // Act
    let (_, _, err) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(
        err,
        "Error    config.json\n\
         \"$schemaVersion\" does not satisfy the schema's \"pattern\" rule\n\n"
    );
}

#[rstest]
#[case::null(json!(null))]
#[case::false_value(json!(false))]
#[case::zero(json!(0))]
#[case::negative_zero(json!(-0.0))]
#[case::empty_text(json!(""))]
fn takes_null_false_zero_and_empty_text_as_empty(#[case] value: Value) {
    // Act
    let result = is_empty(&value);

    // Assert
    assert!(result);
}

#[rstest]
#[case::true_value(json!(true))]
#[case::number(json!(1))]
#[case::text(json!("a"))]
#[case::empty_array(json!([]))]
#[case::empty_object(json!({}))]
fn takes_other_values_as_not_empty(#[case] value: Value) {
    // Act
    let result = is_empty(&value);

    // Assert
    assert!(!result);
}

#[test]
fn spots_a_crab_in_the_file() {
    // Arrange
    let (_dir, cwd) = folder(r#"{"$comment": "🦀"}"#);

    // Act
    let (result, _, _) = load(Path::new("config.json"), &cwd);

    // Assert
    assert_eq!(result.map(|config| config.crab), Ok(true));
}
