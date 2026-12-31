use rstest::rstest;
use serde_json::{Value, json};

use super::{SCHEMA_JSON, Schema, check_config, has_type};

/// Returns the message for the first way `config` fails the configuration schema.
fn failure(config: &Value) -> String {
    check_config(config).unwrap_err().to_string()
}

/// Checks `value` against the schema `schema` gives.
fn check(schema: &Value, value: &Value) -> Result<(), String> {
    Schema::parse(schema)
        .check(value)
        .map_err(|failure| failure.to_string())
}

/// The schema this one copies, which has every setting but the root folder
/// and progress.
const SHARED_SCHEMA_JSON: &str = include_str!("../../../../../../src/checksync.schema.json");

#[test]
fn adds_only_the_root_folder_and_progress_to_the_shared_schema() {
    // Arrange
    let mut schema: Value = serde_json::from_str(SCHEMA_JSON).unwrap();
    let shared: Value = serde_json::from_str(SHARED_SCHEMA_JSON).unwrap();

    // Act
    let properties = schema["properties"].as_object_mut().unwrap();
    properties.shift_remove("root");
    properties.shift_remove("progress");

    // Assert
    assert_eq!(schema, shared);
}

/// Keywords that only describe a schema, so the checker leaves them out on
/// purpose.
const ANNOTATIONS: [&str; 7] = [
    "$schema",
    "$comment",
    "title",
    "description",
    "default",
    "examples",
    "format",
];

/// Returns the path of each keyword in `schema` that gives a rule the
/// checker doesn't apply, such as `/properties/a/maxLength`.
///
/// It looks through the schemas that `properties` and `items` give, which are
/// the only ones the checker reads.
fn unapplied_keywords(schema: &Value) -> Vec<String> {
    let mut found = Vec::new();
    collect_unapplied_keywords(schema, "", &mut found);
    found
}

/// Adds the path of each keyword in `schema`, found at `path`, that gives a
/// rule the checker doesn't apply.
fn collect_unapplied_keywords(schema: &Value, path: &str, found: &mut Vec<String>) {
    let Some(keywords) = schema.as_object() else {
        return;
    };
    for (keyword, value) in keywords {
        let here = format!("{path}/{keyword}");
        match keyword.as_str() {
            "properties" => {
                for (key, child) in value.as_object().into_iter().flatten() {
                    collect_unapplied_keywords(child, &format!("{here}/{key}"), found);
                }
            }
            "items" => collect_unapplied_keywords(value, &here, found),
            _ if ANNOTATIONS.contains(&keyword.as_str()) => {}
            _ if Schema::rule(keywords, keyword, value).is_none() => found.push(here),
            _ => {}
        }
    }
}

#[test]
fn accepts_a_configuration_that_follows_the_schema() {
    // Arrange
    let config = json!({
        "$schema": "./checksync.schema.json",
        "$comment": "c",
        "comments": ["//", "#"],
        "excludeGlobs": ["**/node_modules/**"],
        "rootMarker": ".root",
        "json": true,
        "migration": {"mode": "all", "mappings": [{"to": "u", "from": ["ab/"]}]},
    });

    // Act
    let result = check_config(&config);

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn describes_a_value_of_the_wrong_type() {
    // Act
    let result = failure(&json!({"comments": 5}));

    // Assert
    assert_eq!(
        result,
        "\"comments\" does not satisfy the schema's \"type\" rule"
    );
}

#[test]
fn describes_an_unknown_option() {
    // Act
    let result = failure(&json!({"notAnOption": 1}));

    // Assert
    assert_eq!(result, "\"notAnOption\" is not a known option");
}

#[test]
fn describes_the_first_failure_in_the_order_the_keys_are_given() {
    // Act
    let result = failure(&json!({"zzz": 1, "json": "x", "comments": 5}));

    // Assert
    assert_eq!(
        result,
        "\"json\" does not satisfy the schema's \"type\" rule"
    );
}

#[test]
fn describes_an_item_by_its_index() {
    // Act
    let result = failure(&json!({"comments": ["a", 5, "a"]}));

    // Assert
    assert_eq!(
        result,
        "\"comments/1\" does not satisfy the schema's \"type\" rule"
    );
}

#[test]
fn describes_a_deeply_nested_failure() {
    // Act
    let result = failure(&json!({"migration": {"mappings": [{"to": "u", "from": [""]}]}}));

    // Assert
    assert_eq!(
        result,
        "\"migration/mappings/0/from/0\" does not satisfy the schema's \"minLength\" rule"
    );
}

#[test]
fn describes_an_unknown_nested_option() {
    // Act
    let result = failure(&json!({"migration": {"mappings": [{"from": ["a"], "to": "u", "x": 1}]}}));

    // Assert
    assert_eq!(result, "\"migration/mappings/0/x\" is not a known option");
}

#[test]
fn describes_the_whole_configuration_when_it_fails() {
    // Act
    let result = failure(&json!([]));

    // Assert
    assert_eq!(
        result,
        "The configuration does not satisfy the schema's \"type\" rule"
    );
}

#[rstest]
#[case::unique_items(
    json!({"comments": ["a", "a"]}),
    "\"comments\" does not satisfy the schema's \"uniqueItems\" rule"
)]
#[case::pattern(
    json!({"rootMarker": "a/b"}),
    "\"rootMarker\" does not satisfy the schema's \"pattern\" rule"
)]
#[case::min_items(
    json!({"migration": {"mappings": []}}),
    "\"migration/mappings\" does not satisfy the schema's \"minItems\" rule"
)]
#[case::enum_value(
    json!({"migration": {"mode": "x", "mappings": []}}),
    "\"migration/mode\" does not satisfy the schema's \"enum\" rule"
)]
#[case::required(
    json!({"migration": {}}),
    "\"migration\" does not satisfy the schema's \"required\" rule"
)]
fn names_each_rule_a_value_breaks(#[case] config: Value, #[case] expected: &str) {
    // Act
    let result = failure(&config);

    // Assert
    assert_eq!(result, expected);
}

#[test]
fn applies_the_rules_in_the_order_the_schema_gives_them() {
    // Arrange
    let schema = json!({"required": ["a"], "type": "object"});

    // Act
    let result = check(&schema, &json!(5));

    // Assert
    assert_eq!(
        result,
        Err("The configuration does not satisfy the schema's \"type\" rule".to_owned())
    );
}

#[test]
fn passes_values_of_other_types_by_rules_for_one_type() {
    // Arrange
    let schema = json!({
        "pattern": "^x$",
        "minLength": 2,
        "minItems": 2,
        "uniqueItems": true,
        "required": ["a"],
        "properties": {"a": {"type": "string"}},
        "additionalProperties": false,
        "items": {"type": "string"},
    });

    // Act
    let result = check(&schema, &json!(5));

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn counts_characters_rather_than_bytes_for_a_minimum_length() {
    // Arrange
    let schema = json!({"minLength": 2});

    // Act
    let result = check(&schema, &json!("é"));

    // Assert
    assert!(result.is_err());
}

#[test]
fn leaves_out_rules_that_allow_anything() {
    // Arrange
    let schema = json!({
        "uniqueItems": false,
        "additionalProperties": true,
        "description": "d",
        "format": "uri",
    });

    // Act
    let result = check(&schema, &json!({"a": [1, 1]}));

    // Assert
    assert_eq!(result, Ok(()));
}

#[test]
fn allows_only_the_given_properties_when_there_are_none() {
    // Arrange
    let schema = json!({"additionalProperties": false});

    // Act
    let result = check(&schema, &json!({"a": 1}));

    // Assert
    assert_eq!(result, Err("\"a\" is not a known option".to_owned()));
}

#[test]
fn applies_no_rules_for_a_schema_that_is_not_an_object() {
    // Arrange
    let schema = json!(true);

    // Act
    let result = check(&schema, &json!(5));

    // Assert
    assert_eq!(result, Ok(()));
}

#[rstest]
#[case::string("string", json!("a"))]
#[case::boolean("boolean", json!(true))]
#[case::array("array", json!([]))]
#[case::object("object", json!({}))]
#[case::number("number", json!(1.5))]
#[case::integer("integer", json!(2.0))]
#[case::null("null", json!(null))]
fn matches_a_value_to_its_json_type(#[case] name: &str, #[case] value: Value) {
    // Act
    let result = has_type(&value, name);

    // Assert
    assert!(result);
}

#[rstest]
#[case::string("string", json!(1))]
#[case::boolean("boolean", json!("a"))]
#[case::array("array", json!({}))]
#[case::object("object", json!([]))]
#[case::number("number", json!("1"))]
#[case::integer("integer", json!(2.5))]
#[case::null("null", json!(false))]
fn matches_no_value_to_another_json_type(#[case] name: &str, #[case] value: Value) {
    // Act
    let result = has_type(&value, name);

    // Assert
    assert!(!result);
}

#[test]
fn matches_no_value_to_an_unknown_type() {
    // Act
    let result = has_type(&json!(1), "thing");

    // Assert
    assert!(!result);
}

#[test]
fn applies_every_rule_the_configuration_schema_gives() {
    // Arrange
    let schema: Value = serde_json::from_str(SCHEMA_JSON).unwrap();

    // Act
    let result = unapplied_keywords(&schema);

    // Assert
    assert_eq!(result, Vec::<String>::new());
}

#[test]
fn finds_a_rule_the_checker_does_not_apply() {
    // Arrange
    let schema = json!({
        "type": "object",
        "properties": {"a": {"type": "array", "items": {"maxLength": 3}}},
    });

    // Act
    let result = unapplied_keywords(&schema);

    // Assert
    assert_eq!(result, ["/properties/a/items/maxLength"]);
}

#[test]
fn finds_a_rule_value_the_checker_does_not_apply() {
    // Arrange
    let schema = json!({"additionalProperties": {"type": "string"}});

    // Act
    let result = unapplied_keywords(&schema);

    // Assert
    assert_eq!(result, ["/additionalProperties"]);
}

#[test]
fn does_not_count_annotations_as_rules() {
    // Arrange
    let schema = json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$comment": "c",
        "title": "t",
        "description": "d",
        "default": 1,
        "examples": [1],
        "format": "uri",
    });

    // Act
    let result = unapplied_keywords(&schema);

    // Assert
    assert_eq!(result, Vec::<String>::new());
}

#[rstest]
#[case::auto("auto")]
#[case::crab("🦀")]
#[case::crab_in_letters("crab")]
#[case::none("none")]
fn takes_each_name_for_progress(#[case] name: &str) {
    // Arrange
    let config = json!({"progress": name});

    // Act
    let result = check_config(&config);

    // Assert
    assert_eq!(result, Ok(()));
}
