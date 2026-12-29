//! Checking a configuration against checksync's JSON schema.

use std::fmt;
use std::sync::LazyLock;

use indexmap::IndexMap;
use regex::Regex;
use serde_json::Value;

/// The JSON schema that configuration files follow.
const SCHEMA_JSON: &str = include_str!("../../../../../src/checksync.schema.json");

/// The schema that configuration files follow, read once.
static CONFIG_SCHEMA: LazyLock<Schema> = LazyLock::new(|| {
    Schema::parse(&serde_json::from_str(SCHEMA_JSON).expect("the schema is JSON"))
});

/// Checks a configuration against the configuration file schema.
///
/// # Errors
///
/// Returns the first way the configuration fails the schema, as
/// [`Schema::check`] finds it.
pub(super) fn check_config(config: &Value) -> Result<(), SchemaFailure> {
    CONFIG_SCHEMA.check(config)
}

/// A JSON schema, as the rules it applies, in the order it gives them.
///
/// Only the rules a configuration file's schema uses are applied: `type`,
/// `enum`, `pattern`, `minLength`, `minItems`, `uniqueItems`, `required`,
/// `properties`, `additionalProperties` and `items`. Other keywords, such as
/// `description` or `format`, are left out. A test checks that the
/// configuration schema gives no rule that isn't applied.
#[derive(Debug)]
pub(super) struct Schema {
    rules: Vec<Rule>,
}

/// One rule of a schema, with the keyword that gives it.
#[derive(Debug)]
enum Rule {
    /// The value must be of this JSON type, such as `string`.
    Type(String),
    /// The value must equal one of these.
    Enum(Vec<Value>),
    /// A string must match this pattern.
    Pattern(Regex),
    /// A string must have at least this many characters.
    MinLength(usize),
    /// An array must have at least this many items.
    MinItems(usize),
    /// An array's items must all differ.
    UniqueItems,
    /// An object must have these keys.
    Required(Vec<String>),
    /// An object's values for these keys must follow their schemas.
    Properties(IndexMap<String, Schema>),
    /// An object must have no keys but these.
    NoAdditionalProperties(Vec<String>),
    /// An array's items must follow this schema.
    Items(Box<Schema>),
}

/// The first way a value fails a schema.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SchemaFailure {
    /// The keys and indexes leading to the value that fails, from the top.
    location: Vec<String>,
    /// The keyword of the rule it breaks.
    keyword: &'static str,
}

impl fmt::Display for SchemaFailure {
    /// Writes what fails and how, such as `"comments" does not satisfy the
    /// schema's "type" rule`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let subject = if self.location.is_empty() {
            "The configuration".to_owned()
        } else {
            format!("\"{}\"", self.location.join("/"))
        };
        if self.keyword == "additionalProperties" {
            write!(f, "{subject} is not a known option")
        } else {
            write!(
                f,
                "{subject} does not satisfy the schema's \"{}\" rule",
                self.keyword
            )
        }
    }
}

impl Schema {
    /// Reads a schema from its JSON.
    ///
    /// # Panics
    ///
    /// Panics if a rule's value isn't of the kind its keyword takes, or a
    /// pattern doesn't compile.
    pub(super) fn parse(json: &Value) -> Self {
        let Some(keywords) = json.as_object() else {
            return Self { rules: Vec::new() };
        };
        let rules = keywords
            .iter()
            .filter_map(|(keyword, value)| Self::rule(keywords, keyword, value))
            .collect();
        Self { rules }
    }

    /// Returns the rule a keyword gives, if it gives one that's applied.
    ///
    /// `keywords` is every keyword of the schema, which
    /// `additionalProperties` reads `properties` from.
    fn rule(
        keywords: &serde_json::Map<String, Value>,
        keyword: &str,
        value: &Value,
    ) -> Option<Rule> {
        let count = || usize::try_from(value.as_u64().expect("a count")).expect("a count");
        Some(match keyword {
            "type" => Rule::Type(value.as_str().expect("a type name").to_owned()),
            "enum" => Rule::Enum(value.as_array().expect("an array of values").clone()),
            "pattern" => Rule::Pattern(
                Regex::new(value.as_str().expect("a pattern")).expect("the pattern compiles"),
            ),
            "minLength" => Rule::MinLength(count()),
            "minItems" => Rule::MinItems(count()),
            "uniqueItems" if value == &Value::Bool(true) => Rule::UniqueItems,
            "required" => Rule::Required(
                value
                    .as_array()
                    .expect("an array of keys")
                    .iter()
                    .map(|key| key.as_str().expect("a key").to_owned())
                    .collect(),
            ),
            "properties" => Rule::Properties(
                value
                    .as_object()
                    .expect("an object of schemas")
                    .iter()
                    .map(|(key, schema)| (key.clone(), Self::parse(schema)))
                    .collect(),
            ),
            "additionalProperties" if value == &Value::Bool(false) => Rule::NoAdditionalProperties(
                keywords
                    .get("properties")
                    .and_then(Value::as_object)
                    .map(|properties| properties.keys().cloned().collect())
                    .unwrap_or_default(),
            ),
            "items" => Rule::Items(Box::new(Self::parse(value))),
            _ => return None,
        })
    }

    /// Checks a value against the schema.
    ///
    /// The rules are applied in the order the schema gives them, an object's
    /// values in the order its keys are given, and an array's items in
    /// order. Checking stops at the first failure, which is the one
    /// returned. A rule for one type of value, such as `pattern` for
    /// strings, passes any other type of value.
    ///
    /// # Errors
    ///
    /// Returns the first way the value fails the schema.
    pub(super) fn check(&self, value: &Value) -> Result<(), SchemaFailure> {
        self.check_at(value, &mut Vec::new())
    }

    /// Checks a value found at `location` against the schema.
    fn check_at(&self, value: &Value, location: &mut Vec<String>) -> Result<(), SchemaFailure> {
        for rule in &self.rules {
            let broken = match rule {
                Rule::Type(name) => (!has_type(value, name)).then_some("type"),
                Rule::Enum(values) => (!values.contains(value)).then_some("enum"),
                Rule::Pattern(pattern) => value
                    .as_str()
                    .is_some_and(|text| !pattern.is_match(text))
                    .then_some("pattern"),
                Rule::MinLength(min) => value
                    .as_str()
                    .is_some_and(|text| text.chars().count() < *min)
                    .then_some("minLength"),
                Rule::MinItems(min) => value
                    .as_array()
                    .is_some_and(|items| items.len() < *min)
                    .then_some("minItems"),
                Rule::UniqueItems => value
                    .as_array()
                    .is_some_and(|items| {
                        items
                            .iter()
                            .enumerate()
                            .any(|(index, item)| items[..index].contains(item))
                    })
                    .then_some("uniqueItems"),
                Rule::Required(keys) => value
                    .as_object()
                    .is_some_and(|object| keys.iter().any(|key| !object.contains_key(key)))
                    .then_some("required"),
                Rule::Properties(schemas) => {
                    for (key, child) in value.as_object().into_iter().flatten() {
                        if let Some(schema) = schemas.get(key) {
                            location.push(key.clone());
                            schema.check_at(child, location)?;
                            location.pop();
                        }
                    }
                    None
                }
                Rule::NoAdditionalProperties(known) => {
                    let unknown = value
                        .as_object()
                        .into_iter()
                        .flat_map(|object| object.keys())
                        .find(|key| !known.contains(key));
                    location.extend(unknown.cloned());
                    unknown.map(|_| "additionalProperties")
                }
                Rule::Items(schema) => {
                    for (index, item) in value.as_array().into_iter().flatten().enumerate() {
                        location.push(index.to_string());
                        schema.check_at(item, location)?;
                        location.pop();
                    }
                    None
                }
            };
            if let Some(keyword) = broken {
                return Err(SchemaFailure {
                    location: location.clone(),
                    keyword,
                });
            }
        }
        Ok(())
    }
}

/// Returns whether a value is of the JSON type a schema names, such as `string`.
///
/// An `integer` is a number with no fraction.
fn has_type(value: &Value, name: &str) -> bool {
    match name {
        "string" => value.is_string(),
        "boolean" => value.is_boolean(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "number" => value.is_number(),
        "integer" => value.as_f64().is_some_and(|number| number.fract() == 0.0),
        "null" => value.is_null(),
        _ => false,
    }
}

#[cfg(test)]
mod tests;
