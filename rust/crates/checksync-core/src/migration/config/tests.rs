use indexmap::IndexMap;

use super::{DuplicatePrefixesError, MigrationConfig, MigrationMapping};
use crate::migration::{MigrationMode, MigrationOptions};
use crate::output::{Format, Logger};

type TestLogger = Logger<Vec<u8>, Vec<u8>>;

fn logger() -> TestLogger {
    Logger::new(Vec::new(), Vec::new(), Format::new(false), false)
}

fn config(mode: Option<MigrationMode>, mappings: &[(&[&str], &str)]) -> MigrationConfig {
    MigrationConfig {
        mode,
        mappings: mappings
            .iter()
            .map(|&(from, to)| MigrationMapping {
                from: from.iter().map(|&prefix| prefix.to_owned()).collect(),
                to: to.to_owned(),
            })
            .collect(),
    }
}

fn mappings(pairs: &[(&str, &str)]) -> IndexMap<String, String> {
    pairs
        .iter()
        .map(|&(from, to)| (from.to_owned(), to.to_owned()))
        .collect()
}

/// Reads `config`, and returns the result and what was written to stderr.
fn read(
    config: Option<&MigrationConfig>,
) -> (
    Result<Option<MigrationOptions>, DuplicatePrefixesError>,
    String,
) {
    let mut log = logger();
    let result = MigrationOptions::from_config(config, &mut log);
    let (_, err) = log.into_streams();
    (result, String::from_utf8(err).unwrap())
}

#[test]
fn gives_no_migration_without_a_config() {
    // Act
    let (result, _) = read(None);

    // Assert
    assert_eq!(result, Ok(None));
}

#[test]
fn gives_no_migration_without_mappings() {
    // Arrange
    let config = config(Some(MigrationMode::All), &[]);

    // Act
    let (result, _) = read(Some(&config));

    // Assert
    assert_eq!(result, Ok(None));
}

#[test]
fn maps_each_prefix_to_its_replacement_in_order() {
    // Arrange
    let config = config(
        Some(MigrationMode::All),
        &[(&["b/", "a/"], "https://x/"), (&["c/"], "https://y/")],
    );

    // Act
    let (result, _) = read(Some(&config));

    // Assert
    assert_eq!(
        result,
        Ok(Some(MigrationOptions {
            mode: MigrationMode::All,
            mappings: mappings(&[
                ("b/", "https://x/"),
                ("a/", "https://x/"),
                ("c/", "https://y/")
            ]),
        }))
    );
}

#[test]
fn migrates_missing_tags_without_a_mode() {
    // Arrange
    let config = config(None, &[(&["a/"], "https://x/")]);

    // Act
    let (result, _) = read(Some(&config));

    // Assert
    assert_eq!(
        result.map(|options| options.map(|options| options.mode)),
        Ok(Some(MigrationMode::Missing))
    );
}

#[test]
fn allows_a_prefix_repeated_with_the_same_replacement() {
    // Arrange
    let config = config(
        None,
        &[(&["a/"], "https://x/"), (&["a/", "a/"], "https://x/")],
    );

    // Act
    let (result, _) = read(Some(&config));

    // Assert
    assert_eq!(
        result.map(|options| options.map(|options| options.mappings)),
        Ok(Some(mappings(&[("a/", "https://x/")])))
    );
}

#[test]
fn refuses_a_prefix_mapped_to_more_than_one_replacement() {
    // Arrange
    let config = config(None, &[(&["a/"], "https://x/"), (&["a/"], "https://y/")]);

    // Act
    let (result, _) = read(Some(&config));

    // Assert
    assert_eq!(result, Err(DuplicatePrefixesError));
}

#[test]
fn names_each_duplicated_prefix_and_its_replacements() {
    // Arrange
    let config = config(
        None,
        &[
            (&["a/", "b/"], "https://x/"),
            (&["c/"], "https://z/"),
            (&["b/", "a/"], "https://y/"),
        ],
    );

    // Act
    let (_, err) = read(Some(&config));

    // Assert
    assert_eq!(
        err,
        "Error    Prefix a/ is mapped to multiple targets: https://x/, https://y/\n\
         Error    Prefix b/ is mapped to multiple targets: https://x/, https://y/\n"
    );
}

#[test]
fn writes_the_error_as_the_javascript_does() {
    // Act
    let result = DuplicatePrefixesError.to_string();

    // Assert
    assert_eq!(result, "Duplicate prefixes in migration configuration");
}
