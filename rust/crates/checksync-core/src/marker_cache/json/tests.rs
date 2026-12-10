use std::path::PathBuf;

use serde_json::{Value, json};

use crate::marker_cache::MarkerCache;
use crate::marker_cache::tests::{options, root};

/// Builds the cache of `files` in a new root, and returns it as parsed JSON with the root's path.
fn cache_json(files: &[(&str, &str)], given: &[&str]) -> (Value, PathBuf) {
    let (dir, path) = root(files);
    let given: Vec<PathBuf> = given.iter().map(|name| path.join(name)).collect();
    let cache = MarkerCache::from_files(&options(), &given);
    let json = serde_json::from_str(&cache.to_json()).unwrap();
    drop(dir);
    (json, path)
}

fn key(path: &std::path::Path, name: &str) -> String {
    path.join(name).to_string_lossy().into_owned()
}

#[test]
fn writes_each_file_with_its_entry() {
    // Arrange
    let files = [("a.js", "no tags\n")];

    // Act
    let (json, root) = cache_json(&files, &["a.js"]);

    // Assert
    let a = key(&root, "a.js");
    assert_eq!(
        json,
        json!({
            a.clone(): {
                "readOnly": false,
                "aliases": [a],
                "markers": {},
                "errors": [],
                "lineCount": 1,
            }
        })
    );
}

#[test]
fn writes_a_marker_and_its_targets() {
    // Arrange
    let files = [
        ("a.js", "// sync-start:x 12 b.js\ncontent\n// sync-end:x\n"),
        ("b.js", "no tags\n"),
    ];

    // Act
    let (json, root) = cache_json(&files, &["a.js"]);

    // Assert
    let marker = &json[key(&root, "a.js")]["markers"]["x"];
    assert_eq!(
        (
            &marker["commentStart"],
            &marker["commentEnd"],
            &marker["targets"]["1"]
        ),
        (
            &json!("//"),
            &json!(""),
            &json!({
                "checksum": "12",
                "declaration": "// sync-start:x 12 b.js",
                "target": key(&root, "b.js"),
                "type": "local",
            })
        )
    );
}

#[test]
fn writes_the_checksums_of_a_marker_as_strings() {
    // Arrange
    let files = [(
        "a.js",
        "// sync-start:x https://a.com\ncontent\n// sync-end:x\n",
    )];

    // Act
    let (json, root) = cache_json(&files, &["a.js"]);

    // Assert
    let marker = &json[key(&root, "a.js")]["markers"]["x"];
    assert!(marker["contentChecksum"].is_string() && marker["selfChecksum"].is_string());
}

#[test]
fn writes_a_remote_target_as_remote() {
    // Arrange
    let files = [(
        "a.js",
        "// sync-start:x https://a.com\ncontent\n// sync-end:x\n",
    )];

    // Act
    let (json, root) = cache_json(&files, &["a.js"]);

    // Assert
    assert_eq!(
        json[key(&root, "a.js")]["markers"]["x"]["targets"]["1"]["type"],
        "remote"
    );
}

#[test]
fn writes_no_checksum_and_no_comments_for_an_end_tag_without_a_start() {
    // Arrange
    let files = [("a.js", "// sync-end:x\n")];

    // Act
    let (json, root) = cache_json(&files, &["a.js"]);

    // Assert
    let marker = json[key(&root, "a.js")]["markers"]["x"].clone();
    assert_eq!(
        marker,
        json!({
            "contentChecksum": "No checksum",
            "selfChecksum": marker["selfChecksum"],
            "targets": {},
        })
    );
}

#[test]
fn writes_the_errors_found_reading_a_file() {
    // Arrange
    let files = [("a.js", "// sync-end:x\n")];

    // Act
    let (json, root) = cache_json(&files, &["a.js"]);

    // Assert
    assert_eq!(
        json[key(&root, "a.js")]["errors"][0]["code"],
        "end-tag-without-start-tag"
    );
}

#[test]
fn leaves_out_the_line_count_of_a_file_that_could_not_be_read() {
    // Arrange
    let files = [];

    // Act
    let (json, root) = cache_json(&files, &["missing.js"]);

    // Assert
    assert_eq!(json[key(&root, "missing.js")].get("lineCount"), None);
}

#[test]
fn writes_marker_ids_in_javascript_object_order() {
    // Arrange
    let (dir, path) = root(&[(
        "a.js",
        "// sync-start:b https://a.com\nb\n// sync-end:b\n\
         // sync-start:1 https://a.com\none\n// sync-end:1\n",
    )]);
    let cache = MarkerCache::from_files(&options(), &[path.join("a.js")]);

    // Act
    let json = cache.to_json();
    drop(dir);

    // Assert
    let one = json.find("\"1\":{").unwrap();
    let b = json.find("\"b\":{").unwrap();
    assert!(one < b, "{json}");
}

#[test]
fn writes_without_whitespace() {
    // Arrange
    let (dir, path) = root(&[("a.js", "no tags\n")]);
    let cache = MarkerCache::from_files(&options(), &[path.join("a.js")]);

    // Act
    let json = cache.to_json();
    drop(dir);

    // Assert
    assert!(json.starts_with("{\"") && !json.contains('\n') && !json.contains("\": "));
}

#[test]
fn writes_the_keys_of_an_entry_in_javascript_order() {
    // Arrange
    let (dir, path) = root(&[("a.js", "no tags\n")]);
    let cache = MarkerCache::from_files(&options(), &[path.join("a.js")]);
    let a = serde_json::to_string(&key(&path, "a.js")).unwrap();

    // Act
    let json = cache.to_json();
    drop(dir);

    // Assert
    assert_eq!(
        json,
        format!(
            concat!(
                r#"{{{a}:{{"readOnly":false,"markers":{{}},"aliases":[{a}],"#,
                r#""errors":[],"lineCount":1}}}}"#,
            ),
            a = a,
        )
    );
}

#[test]
fn writes_the_keys_of_a_target_in_javascript_order() {
    // Arrange
    let (dir, path) = root(&[
        ("a.js", "// sync-start:x 12 b.js\ncontent\n// sync-end:x\n"),
        ("b.js", "no tags\n"),
    ]);
    let cache = MarkerCache::from_files(&options(), &[path.join("a.js")]);
    let b = serde_json::to_string(&key(&path, "b.js")).unwrap();

    // Act
    let json = cache.to_json();
    drop(dir);

    // Assert
    let expected = format!(
        r#"{{"target":{b},"type":"local","checksum":"12","declaration":"// sync-start:x 12 b.js"}}"#
    );
    assert!(json.contains(&expected), "{json}");
}
