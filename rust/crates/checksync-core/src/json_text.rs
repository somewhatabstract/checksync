//! Writing values as indented JSON text.

use serde::Serialize;
use serde_json::ser::PrettyFormatter;

/// Returns a value as JSON, with each level indented by four spaces.
///
/// # Panics
///
/// Panics if the value can't be written as JSON, such as a map whose keys
/// aren't strings, which the values given here never are.
pub(crate) fn indented_json(value: &impl Serialize) -> String {
    let mut json = Vec::new();
    let mut serializer =
        serde_json::Serializer::with_formatter(&mut json, PrettyFormatter::with_indent(b"    "));
    value
        .serialize(&mut serializer)
        .expect("the value is always valid JSON");
    String::from_utf8(json).expect("serde_json writes UTF-8")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::indented_json;

    #[test]
    fn indents_each_level_by_four_spaces() {
        // Act
        let result = indented_json(&json!({"a": [1]}));

        // Assert
        assert_eq!(result, "{\n    \"a\": [\n        1\n    ]\n}");
    }
}
