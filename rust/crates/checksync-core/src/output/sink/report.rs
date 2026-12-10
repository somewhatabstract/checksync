//! The JSON report of a run's problems, as checksync's JavaScript writes it with `--json`.

use indexmap::IndexMap;
use serde::{Serialize, Serializer};
use serde_json::ser::PrettyFormatter;

use crate::errors::ErrorDetails;
use crate::js::js_object_keys;
use crate::release::{VERSION, platform};

/// The JSON report of the problems in a run's files.
///
/// It names the version and platform that ran, then gives the command that
/// fixes the fixable problems, and then each file's problems, by its path
/// from its root, and then the files fixed, if tags were fixed. The
/// JavaScript has no platform, since it runs on Node.js anywhere.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct JsonReport<'a> {
    version: &'static str,
    platform: String,
    launch_string: String,
    files: JsFiles<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fixed: Option<&'a [String]>,
}

impl<'a> JsonReport<'a> {
    /// Creates the report of `files`' problems.
    ///
    /// `launch_string` is the command that fixes the fixable ones, and
    /// `fixed` names the files whose tags were fixed, when tags were fixed.
    pub(super) fn new(
        launch_string: String,
        files: &'a IndexMap<String, Vec<ErrorDetails>>,
        fixed: Option<&'a [String]>,
    ) -> Self {
        Self {
            version: VERSION,
            platform: platform(),
            launch_string,
            files: JsFiles(files),
            fixed,
        }
    }

    /// Returns the report as JSON.
    ///
    /// It's indented by four spaces, as the JavaScript's `JSON.stringify` writes it.
    pub(super) fn to_json(&self) -> String {
        let mut json = Vec::new();
        let mut serializer = serde_json::Serializer::with_formatter(
            &mut json,
            PrettyFormatter::with_indent(b"    "),
        );
        self.serialize(&mut serializer)
            .expect("a report is always valid JSON");
        String::from_utf8(json).expect("serde_json writes UTF-8")
    }
}

/// Each file's problems, written with the files in the order a JavaScript object keeps them.
#[derive(Debug)]
struct JsFiles<'a>(&'a IndexMap<String, Vec<ErrorDetails>>);

impl Serialize for JsFiles<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(
            js_object_keys(self.0)
                .into_iter()
                .map(|file| (file, &self.0[file])),
        )
    }
}

#[cfg(test)]
mod tests {
    use indexmap::IndexMap;
    use serde_json::{Value, json};

    use super::JsonReport;
    use crate::errors::{ErrorCode, ErrorDetails, ErrorLocation, FixAction};
    use crate::release::{VERSION, platform};

    fn report_json(files: &IndexMap<String, Vec<ErrorDetails>>) -> String {
        JsonReport::new("checksync -u a.js".to_owned(), files, None).to_json()
    }

    fn mismatch() -> ErrorDetails {
        ErrorDetails {
            marker_id: Some("x".to_owned()),
            reason: "changed".to_owned(),
            code: ErrorCode::MismatchedChecksum,
            location: Some(ErrorLocation::at_line(3)),
            fix: Some(FixAction::Replace {
                line: 4,
                text: "// sync-start:x 2 b.js".to_owned(),
                description: "Updated".to_owned(),
                declaration: "// sync-start:x 1 b.js".to_owned(),
            }),
        }
    }

    #[test]
    fn writes_the_version_platform_launch_string_and_files() {
        // Arrange
        let files = IndexMap::from([("a.js".to_owned(), vec![mismatch()])]);

        // Act
        let report: Value = serde_json::from_str(&report_json(&files)).unwrap();

        // Assert
        assert_eq!(
            report,
            json!({
                "version": VERSION,
                "platform": platform(),
                "launchString": "checksync -u a.js",
                "files": {
                    "a.js": [{
                        "markerID": "x",
                        "reason": "changed",
                        "code": "mismatched-checksum",
                        "location": {"line": 3},
                        "fix": {
                            "type": "replace",
                            "line": 4,
                            "text": "// sync-start:x 2 b.js",
                            "description": "Updated",
                            "declaration": "// sync-start:x 1 b.js",
                        },
                    }],
                },
            })
        );
    }

    #[test]
    fn writes_the_files_fixed_after_the_files() {
        // Arrange
        let files = IndexMap::from([("a.js".to_owned(), vec![mismatch()])]);
        let fixed = ["a.js".to_owned()];

        // Act
        let json = JsonReport::new("checksync".to_owned(), &files, Some(&fixed)).to_json();

        // Assert
        assert!(
            json.ends_with("    },\n    \"fixed\": [\n        \"a.js\"\n    ]\n}"),
            "{json}"
        );
    }

    #[test]
    fn writes_a_missing_marker_id_as_null_and_leaves_out_a_missing_location_and_fix() {
        // Arrange
        let error = ErrorDetails {
            marker_id: None,
            reason: "bad".to_owned(),
            code: ErrorCode::CouldNotParse,
            location: None,
            fix: None,
        };
        let files = IndexMap::from([("a.js".to_owned(), vec![error])]);

        // Act
        let report: Value = serde_json::from_str(&report_json(&files)).unwrap();

        // Assert
        assert_eq!(
            report["files"]["a.js"][0],
            json!({"markerID": null, "reason": "bad", "code": "could-not-parse"})
        );
    }

    #[test]
    fn writes_the_columns_of_a_location_that_has_them() {
        // Arrange
        let error = ErrorDetails {
            location: Some(ErrorLocation {
                line: 2,
                start_column: Some(5),
                end_column: Some(9),
            }),
            ..mismatch()
        };
        let files = IndexMap::from([("a.js".to_owned(), vec![error])]);

        // Act
        let report: Value = serde_json::from_str(&report_json(&files)).unwrap();

        // Assert
        assert_eq!(
            report["files"]["a.js"][0]["location"],
            json!({"line": 2, "startColumn": 5, "endColumn": 9})
        );
    }

    #[test]
    fn writes_a_fix_that_deletes_a_line_with_its_type() {
        // Arrange
        let error = ErrorDetails {
            fix: Some(FixAction::Delete {
                line: 7,
                description: "Removed".to_owned(),
                declaration: "// sync-start:x 1 b.js".to_owned(),
            }),
            ..mismatch()
        };
        let files = IndexMap::from([("a.js".to_owned(), vec![error])]);

        // Act
        let report: Value = serde_json::from_str(&report_json(&files)).unwrap();

        // Assert
        assert_eq!(
            report["files"]["a.js"][0]["fix"],
            json!({
                "type": "delete",
                "line": 7,
                "description": "Removed",
                "declaration": "// sync-start:x 1 b.js",
            })
        );
    }

    #[test]
    fn writes_files_in_javascript_object_order() {
        // Arrange
        let files = IndexMap::from([
            ("b.js".to_owned(), vec![mismatch()]),
            ("7".to_owned(), vec![mismatch()]),
            ("a.js".to_owned(), vec![mismatch()]),
        ]);

        // Act
        let json = report_json(&files);

        // Assert
        let order: Vec<usize> = ["\"7\"", "\"b.js\"", "\"a.js\""]
            .iter()
            .map(|key| json.find(key).unwrap())
            .collect();
        assert!(order.is_sorted());
    }

    #[test]
    fn indents_by_four_spaces_as_javascript_does() {
        // Arrange
        let files = IndexMap::new();

        // Act
        let json = report_json(&files);

        // Assert
        assert_eq!(
            json,
            format!(
                "{{\n    \"version\": \"{VERSION}\",\n    \"platform\": \"{}\",\n    \
                 \"launchString\": \"checksync -u a.js\",\n    \"files\": {{}}\n}}",
                platform()
            )
        );
    }
}
