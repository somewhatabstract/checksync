use indexmap::IndexMap;

use super::{DuplicatePrefixesError, MigrationConfig, MigrationMapping};
use crate::migration::{MigrationMode, MigrationOptions};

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

/// Reads `config`.
fn read(
    config: Option<&MigrationConfig>,
) -> Result<Option<MigrationOptions>, DuplicatePrefixesError> {
    MigrationOptions::from_config(config)
}

#[test]
fn gives_no_migration_without_a_config() {
    // Act
    let result = read(None);

    // Assert
    assert_eq!(result, Ok(None));
}

#[test]
fn gives_no_migration_without_mappings() {
    // Arrange
    let config = config(Some(MigrationMode::All), &[]);

    // Act
    let result = read(Some(&config));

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
    let result = read(Some(&config));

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
    let result = read(Some(&config));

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
    let result = read(Some(&config));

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
    let result = read(Some(&config));

    // Assert
    assert!(result.is_err());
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
    let result = read(Some(&config));

    // Assert
    assert_eq!(
        result,
        Err(DuplicatePrefixesError {
            problems: vec![
                "Prefix a/ is mapped to multiple targets: https://x/, https://y/".to_owned(),
                "Prefix b/ is mapped to multiple targets: https://x/, https://y/".to_owned(),
            ]
        })
    );
}

#[test]
fn writes_the_duplicate_prefixes_error() {
    // Act
    let result = DuplicatePrefixesError {
        problems: Vec::new(),
    }
    .to_string();

    // Assert
    assert_eq!(result, "Duplicate prefixes in migration configuration");
}
