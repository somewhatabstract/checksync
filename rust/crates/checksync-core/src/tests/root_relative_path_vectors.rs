//! Checks [`root_relative_path`] against the root-relative path vectors.
//!
//! The vectors are shared with the TypeScript implementation.

use std::fs;
use std::path::{MAIN_SEPARATOR_STR, Path};

use crate::relative_path::root_relative_path;
use serde::Deserialize;

/// What a vector expects: a relative path, or an error message.
#[derive(Deserialize, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Expected {
    Path(String),
    Error(String),
}

/// One entry in the shared vector table.
#[derive(Deserialize)]
struct Vector {
    description: String,
    file: String,
    marker: Option<String>,
    expected: Expected,
}

/// The shared table: the markers to create, and the vectors.
///
/// A marker that ends with `/` is created as a folder.
#[derive(Deserialize)]
struct Table {
    markers: Vec<String>,
    vectors: Vec<Vector>,
}

const TABLE: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../../__conformance__/root-relative-path-vectors.json"
));

#[test]
fn gives_every_shared_root_relative_vector() {
    // Arrange
    let table: Table = serde_json::from_str(TABLE).expect("valid vector table");
    assert!(!table.vectors.is_empty(), "the vector table has no vectors");
    let parent = tempfile::TempDir::new().unwrap();
    let root = parent.path().join("root");
    for marker in &table.markers {
        if marker.ends_with('/') {
            fs::create_dir_all(root.join(marker)).unwrap();
        } else {
            let marker = root.join(marker);
            fs::create_dir_all(marker.parent().unwrap()).unwrap();
            fs::write(marker, "").unwrap();
        }
    }
    let root_text = root.display().to_string();

    // Act
    let mismatches: Vec<String> = table
        .vectors
        .iter()
        .filter_map(|vector| {
            let file = vector.file.replace("<root>", &root_text);
            let actual = match root_relative_path(Path::new(&file), vector.marker.as_deref()) {
                Ok(path) => Expected::Path(path.display().to_string()),
                Err(error) => Expected::Error(error.to_string()),
            };
            // A relative file path comes back as given, so its expected path
            // keeps its `/`.
            let as_given = !vector.file.starts_with("<root>");
            let wanted = match &vector.expected {
                Expected::Path(path) if as_given => Expected::Path(path.clone()),
                Expected::Path(path) => Expected::Path(path.replace('/', MAIN_SEPARATOR_STR)),
                Expected::Error(message) => Expected::Error(message.replace("<root>", &root_text)),
            };
            (actual != wanted).then(|| {
                format!(
                    "{}: expected {wanted:?}, got {actual:?}",
                    vector.description
                )
            })
        })
        .collect();

    // Assert
    assert_eq!(mismatches, Vec::<String>::new());
}
